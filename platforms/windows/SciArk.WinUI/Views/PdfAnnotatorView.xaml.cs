using System.Collections.ObjectModel;
using System.Diagnostics;
using System.IO;
using System.Globalization;
using Microsoft.UI;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Input;
using Microsoft.UI.Xaml.Media;
using Microsoft.UI.Xaml.Media.Imaging;
using Microsoft.UI.Xaml.Shapes;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.Data.Pdf;
using Windows.Foundation;
using Windows.Storage;
using Windows.Storage.Streams;

namespace SciArk.WinUI.Views;

/// <summary>
/// M3.3 / M3.4 annotated PDF reader. Pages are rasterized with <see cref="PdfDocument"/> and each page
/// gets a transparent <see cref="Canvas"/> on top that stores normalized geometry (0..1 of the page
/// box), so stored annotations survive zoom, window size and scroll offset.
/// <para>
/// Every write goes through <c>papers.saveAnnotation</c>/<c>papers.deleteAnnotation</c>. Editing an
/// annotation re-sends the same id (the core upserts by id and keeps <c>createdAt</c>); a failed write
/// rolls the change back instead of leaving a mark that only looks saved. Undo/redo is an in-memory
/// stack that spans the whole reading session (all pages, global), not per page, and it is empty again
/// after the reader closes.
/// </para>
/// </summary>
public sealed partial class PdfAnnotatorView : UserControl
{
    private const double PageRenderWidth = 760;
    private const int MaxRenderedPages = 60;
    private const double MinimumNormalizedArea = 0.0004;
    private const double HighlightOpacity = 0.28;
    private const double InkWidth = 0.0022;
    private const double NoteWidth = 0.024;
    private const double NoteHeight = 0.016;

    // Editing geometry, in screen pixels at the current render width.
    private const double HitTolerancePx = 7;
    private const double CornerHandlePx = 10;
    private const double CornerGrabPx = 13;
    private const double MinimumEditDelta = 0.002;

    private readonly Dictionary<int, Canvas> _canvases = [];
    private readonly Dictionary<int, FrameworkElement> _pageHosts = [];
    private readonly List<PaperAnnotation> _annotations = [];
    private readonly List<EditOperation> _undoStack = [];
    private readonly List<EditOperation> _redoStack = [];
    private double _renderWidth = PageRenderWidth;

    private string? _projectId;
    private string? _paperId;
    private PdfDocument? _document;
    private Stream? _pdfStream;
    private AnnotatorTool _tool = AnnotatorTool.None;
    private string _color = "#c8a24a";
    private int _currentPage = 1;
    private bool _saving;
    private bool _annotationsUnavailable;

    // Currently selected annotation (a live object from _annotations, re-bound after every refresh).
    private PaperAnnotation? _selected;

    // Live move/resize state. The draft is a clone so a failed save never leaves the in-memory list
    // inconsistent with what the core stored.
    private bool _editing;
    private EditDragMode _editDragMode = EditDragMode.None;
    private int _resizeCorner = -1;
    private Point _editStart;
    private PaperAnnotation? _editOriginal;
    private PaperAnnotation? _dragDraft;
    private bool _editDirty;

    // Live drag state for a newly drawn stroke on the page canvas that owns the pointer.
    private Canvas? _dragCanvas;
    private int _dragPage;
    private Point _dragStart;
    private Shape? _liveRect;
    private Polyline? _liveStroke;
    private List<Point>? _strokePoints;
    private bool _dragging;

    public PdfAnnotatorView()
    {
        InitializeComponent();
        SetTool(AnnotatorTool.None);
        UpdateAnnotationSummary();
        UpdateSelectionState();
    }

    public enum AnnotatorTool
    {
        None,
        Select,
        Highlight,
        Ink,
        Note,
        Eraser
    }

    private enum EditDragMode
    {
        None,
        Move,
        Resize
    }

    private enum EditKind
    {
        Add,
        Delete,
        Update
    }

    /// <summary>
    /// One reversible user action. <see cref="Before"/> is the record as the core had it (null for a
    /// fresh annotation) and <see cref="After"/> the record after the action (null for a deletion).
    /// </summary>
    private sealed class EditOperation
    {
        public EditKind Kind { get; init; }

        public PaperAnnotation? Before { get; init; }

        public PaperAnnotation? After { get; init; }
    }

    private sealed record ExportOptions(List<int>? Pages, bool IncludeNotes);

    /// <summary>Page groups shown in the right-hand list, rebuilt on every refresh.</summary>
    public ObservableCollection<AnnotationGroup> Groups { get; } = [];

    public string PaperId => _paperId ?? string.Empty;

    public string PaperTitle { get; private set; } = string.Empty;

    public int AnnotationCount => _annotations.Count;

    /// <summary>Announced after a save/delete so the hosting page can refresh its meta line.</summary>
    public event EventHandler? AnnotationsChanged;

    /// <summary>
    /// Opens one paper's PDF and its annotations. Pages render first so reading works even when the
    /// core predates the M3.3 contract; annotations then load (or degrade to a notice).
    /// </summary>
    public async Task OpenAsync(string projectId, string paperId, string title, string pdfPath)
    {
        _projectId = projectId;
        _paperId = paperId;
        PaperTitle = title;

        _annotations.Clear();
        _undoStack.Clear();
        _redoStack.Clear();
        _selected = null;
        ClearEditState();
        _annotationsUnavailable = false;
        _currentPage = 1;
        HideNotice();
        ShowReaderState("正在打开 PDF…");
        ToolStateText.Text = "正在载入页面…";
        UpdateAnnotationSummary();
        UpdateSelectionState();
        Groups.Clear();

        await RenderPagesAsync(pdfPath);
        await LoadAnnotationsAsync();
    }

    /// <summary>Drops the rendered document when the hosting page closes the reader.</summary>
    public void Unload()
    {
        ClearDragState();
        ClearEditState();
        PageHost.Children.Clear();
        _canvases.Clear();
        _pageHosts.Clear();
        _document = null;
        _annotations.Clear();
        _undoStack.Clear();
        _redoStack.Clear();
        _selected = null;
        Groups.Clear();
        _projectId = null;
        _paperId = null;
        PaperTitle = string.Empty;
        _annotationsUnavailable = false;
        HideNotice();
        ShowReaderState("正在打开 PDF…");
        UpdateAnnotationSummary();
        UpdateSelectionState();
    }

    // ---------------------------------------------------------------------------------------
    // Rendering
    // ---------------------------------------------------------------------------------------

    private async Task RenderPagesAsync(string pdfPath)
    {
        try
        {
            PageHost.Children.Clear();
            _canvases.Clear();
            _pageHosts.Clear();

            // Unpackaged WinUI cannot use StorageFile for arbitrary paths (UnauthorizedAccessException),
            // so the PDF is opened as a plain file stream and handed to PdfDocument directly.
            _pdfStream?.Dispose();
            _pdfStream = File.OpenRead(pdfPath);
            _document = await PdfDocument.LoadFromStreamAsync(_pdfStream.AsRandomAccessStream());
            if (_document.PageCount == 0)
            {
                ShowReaderState("这份 PDF 没有可渲染的页面。");
                return;
            }

            // 页面按当前阅读区宽度渲染：覆盖层在不同 DPI 下宽度差别很大，固定 760 会把页面裁掉。
            var available = ActualWidth > 320 ? ActualWidth - 296 - 12 - 36 : PageRenderWidth;
            _renderWidth = Math.Clamp(available, 280, 900);

            var pageCount = (int)Math.Min(_document.PageCount, MaxRenderedPages);
            UpdatePageState(pageCount);

            for (var index = 0; index < pageCount; index++)
            {
                using var page = _document.GetPage((uint)index);
                var size = page.Size;
                if (size.Width <= 0 || size.Height <= 0)
                {
                    continue;
                }

                var pageHeight = Math.Max(1, Math.Round(size.Height / size.Width * _renderWidth));
                using var stream = new InMemoryRandomAccessStream();
                await page.RenderToStreamAsync(stream, new PdfPageRenderOptions
                {
                    DestinationWidth = (uint)_renderWidth,
                    DestinationHeight = (uint)pageHeight
                });
                stream.Seek(0);

                var bitmap = new BitmapImage();
                await bitmap.SetSourceAsync(stream);

                var pageNumber = index + 1;
                var image = new Image
                {
                    Source = bitmap,
                    Width = _renderWidth,
                    Height = pageHeight,
                    Stretch = Stretch.Uniform
                };

                // Transparent background is what makes the empty page area hit-testable once a tool
                // is armed; while no tool is armed the canvas stays transparent to pointer events so
                // the ScrollViewer keeps scrolling normally.
                var canvas = new Canvas
                {
                    Width = _renderWidth,
                    Height = pageHeight,
                    Background = new SolidColorBrush(Colors.Transparent),
                    IsHitTestVisible = false
                };
                canvas.PointerPressed += (_, args) => OnCanvasPointerPressed(pageNumber, canvas, args);
                canvas.PointerMoved += (_, args) => OnCanvasPointerMoved(canvas, args);
                canvas.PointerReleased += (_, args) => OnCanvasPointerReleased(canvas, args);
                canvas.PointerCaptureLost += (_, _) => CancelDrag(canvas);
                canvas.PointerCanceled += (_, _) => CancelDrag(canvas);

                var surface = new Grid { Width = _renderWidth, Height = pageHeight };
                surface.Children.Add(image);
                surface.Children.Add(canvas);

                var caption = new TextBlock
                {
                    Text = $"第 {pageNumber} 页",
                    Style = (Style)Application.Current.Resources["CaptionTextStyle"],
                    Margin = new Thickness(0, 0, 0, 2)
                };

                var host = new StackPanel { Spacing = 4, HorizontalAlignment = HorizontalAlignment.Center };
                host.Children.Add(caption);
                host.Children.Add(surface);

                _canvases[pageNumber] = canvas;
                _pageHosts[pageNumber] = host;
                PageHost.Children.Add(host);
            }

            ReaderStatePanel.Visibility = Visibility.Collapsed;
            PageScroll.Visibility = Visibility.Visible;
            ToolStateText.Text = "阅读模式：页面可以正常滚动；选择画笔后才能在页面上标注。";
        }
        catch (Exception ex)
        {
            ShowReaderState("无法渲染这份 PDF：" + ex.Message);
            ShowNotice("无法渲染这份 PDF：" + ex.Message);
        }
        finally
        {
            ApplyToolHitTesting();
        }
    }

    private void UpdatePageState(int rendered)
    {
        if (_document is null)
        {
            PageStateText.Text = "当前：第 1 页";
            return;
        }

        var note = _document.PageCount > rendered
            ? $"（渲染前 {rendered} 页以控制内存）"
            : string.Empty;
        PageStateText.Text = $"当前：第 1 页 · 共 {_document.PageCount} 页{note}";
    }

    // ---------------------------------------------------------------------------------------
    // Core round-trips
    // ---------------------------------------------------------------------------------------

    private async Task LoadAnnotationsAsync()
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null)
        {
            return;
        }

        try
        {
            var result = await Task.Run(() => App.Core.GetAnnotations(projectId, paperId));
            ReplaceAnnotations(result.Annotations);
            _annotationsUnavailable = false;
            HideNotice();
        }
        catch (Exception ex)
        {
            _annotationsUnavailable = true;
            _selected = null;
            ReplaceAnnotations([]);
            ShowNotice(DescribeError(ex, "读取标注"));
            SetDrawingEnabled(false);
        }

        RefreshGroups();
        RenderAllAnnotations();
        UpdateAnnotationSummary();
        UpdateSelectionState();
    }

    private void ReplaceAnnotations(IEnumerable<PaperAnnotation> annotations)
    {
        var selectedId = _selected?.Id;
        _annotations.Clear();
        _annotations.AddRange(annotations
            .Where(annotation => annotation is not null)
            .OrderBy(annotation => annotation.Page)
            .ThenBy(annotation => annotation.CreatedAt, StringComparer.Ordinal));
        _selected = FindById(selectedId);
    }

    private PaperAnnotation? FindById(string? id) =>
        string.IsNullOrWhiteSpace(id)
            ? null
            : _annotations.FirstOrDefault(annotation => annotation.Id == id);

    /// <summary>
    /// Saves one annotation (create or edit; the id decides which) and refreshes every surface.
    /// Returns the record as the core stored it, or null when the write failed (callers then roll
    /// their own draft back).
    /// </summary>
    private async Task<PaperAnnotation?> SaveToCoreAsync(
        PaperAnnotation annotation,
        Canvas? canvas,
        FrameworkElement? visual,
        string? successMessage = null)
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null || _saving)
        {
            return null;
        }

        _saving = true;
        ShowListState($"正在保存第 {annotation.Page} 页的标注…");
        try
        {
            var result = await Task.Run(() => App.Core.SaveAnnotation(projectId, paperId, annotation));
            ReplaceAnnotations(result.Annotations);
            var stored = result.Annotation;

            _annotationsUnavailable = false;
            HideNotice();
            RefreshGroups();
            RenderAllAnnotations();
            UpdateAnnotationSummary();
            UpdateSelectionState();
            ShowListState(successMessage
                ?? $"已保存{AnnotationListItem.KindText(stored?.Kind ?? annotation.Kind)}（第 {annotation.Page} 页）。");
            AnnotationsChanged?.Invoke(this, EventArgs.Empty);
            return stored ?? annotation;
        }
        catch (Exception ex)
        {
            // Roll back the temporary stroke: nothing stays on the page that the core does not know
            // about, otherwise the reader would look like it had saved.
            if (visual is not null && canvas is not null)
            {
                canvas.Children.Remove(visual);
            }

            ShowListState(DescribeError(ex, "保存标注"));
            RenderAllAnnotations();
            return null;
        }
        finally
        {
            _saving = false;
        }
    }

    private async Task<bool> DeleteFromCoreAsync(string id)
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null || string.IsNullOrWhiteSpace(id))
        {
            return false;
        }

        try
        {
            var result = await Task.Run(() => App.Core.DeleteAnnotation(projectId, paperId, id));
            ReplaceAnnotations(result.Annotations);
            RefreshGroups();
            RenderAllAnnotations();
            UpdateAnnotationSummary();
            UpdateSelectionState();
            AnnotationsChanged?.Invoke(this, EventArgs.Empty);
            return true;
        }
        catch (Exception ex)
        {
            ShowListState(DescribeError(ex, "删除标注"));
            return false;
        }
    }

    // ---------------------------------------------------------------------------------------
    // Undo / redo (in-memory, one stack for the whole reading session: all pages are mixed)
    // ---------------------------------------------------------------------------------------

    private void PushOperation(EditKind kind, PaperAnnotation? before, PaperAnnotation? after)
    {
        _undoStack.Add(new EditOperation { Kind = kind, Before = before, After = after });
        _redoStack.Clear();
        UpdateUndoButtons();
    }

    private void UpdateUndoButtons()
    {
        var enabled = !_annotationsUnavailable && !_saving;
        UndoButton.IsEnabled = enabled && _undoStack.Count > 0;
        RedoButton.IsEnabled = enabled && _redoStack.Count > 0;
    }

    private async void OnUndoClick(object sender, RoutedEventArgs e) => await UndoAsync();

    private async void OnRedoClick(object sender, RoutedEventArgs e) => await RedoAsync();

    private async Task UndoAsync()
    {
        if (_undoStack.Count == 0)
        {
            ShowListState("没有可撤销的改动：本次阅读会话还没有产生标注操作。");
            return;
        }

        var operation = _undoStack[^1];
        var applied = await ApplyOperationAsync(operation, inverse: true);
        if (!applied)
        {
            ShowListState("撤销失败：核心没有接受这次回滚，页面保持原样。");
            return;
        }

        _undoStack.RemoveAt(_undoStack.Count - 1);
        _redoStack.Add(operation);
        UpdateUndoButtons();
        ShowListState($"已撤销一步（{DescribeOperation(operation)}）。");
    }

    private async Task RedoAsync()
    {
        if (_redoStack.Count == 0)
        {
            ShowListState("没有可重做的改动。");
            return;
        }

        var operation = _redoStack[^1];
        var applied = await ApplyOperationAsync(operation, inverse: false);
        if (!applied)
        {
            ShowListState("重做失败：核心没有接受这次改动。");
            return;
        }

        _redoStack.RemoveAt(_redoStack.Count - 1);
        _undoStack.Add(operation);
        UpdateUndoButtons();
        ShowListState($"已重做一步（{DescribeOperation(operation)}）。");
    }

    private async Task<bool> ApplyOperationAsync(EditOperation operation, bool inverse)
    {
        // Redoing an Add or undoing a Delete both mean "put this record back, same id".
        var target = inverse ? operation.Before : operation.After;
        var removeInstead = inverse
            ? operation.Kind == EditKind.Add
            : operation.Kind == EditKind.Delete;

        if (removeInstead)
        {
            var id = (inverse ? operation.After : operation.Before)?.Id;
            return !string.IsNullOrWhiteSpace(id) && await DeleteFromCoreAsync(id!);
        }

        return target is not null && await SaveToCoreAsync(target, null, null) is not null;
    }

    private static string DescribeOperation(EditOperation operation) => operation.Kind switch
    {
        EditKind.Add => "新增标注",
        EditKind.Delete => "删除标注",
        _ => "编辑标注"
    };

    private async Task DeleteWithUndoAsync(PaperAnnotation annotation, string successMessage)
    {
        if (string.IsNullOrWhiteSpace(annotation.Id))
        {
            return;
        }

        if (await DeleteFromCoreAsync(annotation.Id))
        {
            PushOperation(EditKind.Delete, CloneAnnotation(annotation), null);
            ShowListState(successMessage);
        }
        else
        {
            ShowListState("删除没有完成，标注仍在页面上。");
        }
    }

    // ---------------------------------------------------------------------------------------
    // Export (M3.4: page subset + includeNotes)
    // ---------------------------------------------------------------------------------------

    private async void OnExportClick(object sender, RoutedEventArgs e)
    {
        await ExportAsync();
    }

    private async Task ExportAsync()
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null)
        {
            return;
        }

        if (_annotationsUnavailable)
        {
            ShowListState("当前核心没有标注契约，无法导出标注 PDF；PDF 阅读不受影响。");
            return;
        }

        var options = await PromptExportOptionsAsync();
        if (options is null)
        {
            ShowListState("已取消导出。");
            return;
        }

        ExportButton.IsEnabled = false;
        ShowListState("正在把标注压平进 PDF 副本…");
        try
        {
            var pages = options.Pages;
            var includeNotes = options.IncludeNotes;
            var result = await Task.Run(() => App.Core.GetAnnotatedPdf(projectId, paperId, pages, includeNotes));
            if (string.IsNullOrWhiteSpace(result.Path) || !File.Exists(result.Path))
            {
                ShowListState("核心返回的标注 PDF 路径不存在，已取消打开资源管理器。");
                return;
            }

            Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{result.Path}\"")
            {
                UseShellExecute = true
            });

            var scope = pages is { Count: > 0 } ? $"第 {FormatPageList(pages)} 页" : "全部页";
            var notes = includeNotes ? "含备注标记" : "只画几何、不含备注";
            var included = result.IncludedPages is { Count: > 0 }
                ? $"；复制件实际包含第 {FormatPageList(result.IncludedPages)} 页"
                : string.Empty;
            ShowListState($"已导出标注 PDF：{scope}、{result.Annotations} 条标注、{notes}{included}，已在资源管理器中定位。");
        }
        catch (Exception ex)
        {
            ShowListState(DescribeError(ex, "导出标注 PDF"));
        }
        finally
        {
            ExportButton.IsEnabled = true;
        }
    }

    /// <summary>
    /// Shows the small export sheet: page scope (all / current / custom range) plus "include notes".
    /// Returns null when the user cancels; an unparsable range keeps the dialog open with an inline
    /// Chinese reason instead of guessing what the user meant.
    /// </summary>
    private async Task<ExportOptions?> PromptExportOptionsAsync()
    {
        if (_document is null)
        {
            ShowListState("PDF 还没有载入完成，暂时不能导出。");
            return null;
        }

        var totalPages = (int)_document.PageCount;

        var rangeBox = new ComboBox { MinWidth = 240, SelectedIndex = 0, HorizontalAlignment = HorizontalAlignment.Stretch };
        rangeBox.Items.Add(new ComboBoxItem { Content = "全部页" });
        rangeBox.Items.Add(new ComboBoxItem { Content = $"仅当前页（第 {_currentPage} 页）" });
        rangeBox.Items.Add(new ComboBoxItem { Content = "自定义页范围" });

        var pagesBox = new TextBox
        {
            PlaceholderText = "例如 1,3-5",
            IsEnabled = false,
            Margin = new Thickness(0, 6, 0, 0)
        };
        rangeBox.SelectionChanged += (_, _) => pagesBox.IsEnabled = rangeBox.SelectedIndex == 2;

        var notesCheck = new CheckBox
        {
            Content = "包含备注标记",
            IsChecked = true,
            Margin = new Thickness(0, 12, 0, 0)
        };

        var hint = new TextBlock
        {
            Text = $"这份 PDF 共 {totalPages} 页。只导出部分页时，复制件只保留这些页，其他页上的标注会被忽略。",
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 10, 0, 0),
            Style = (Style)Application.Current.Resources["CaptionTextStyle"]
        };

        var error = new TextBlock
        {
            Visibility = Visibility.Collapsed,
            TextWrapping = TextWrapping.Wrap,
            Margin = new Thickness(0, 8, 0, 0),
            Foreground = (Brush)Application.Current.Resources["RedBrush"],
            Style = (Style)Application.Current.Resources["CaptionTextStyle"]
        };

        var content = new StackPanel { Spacing = 4 };
        content.Children.Add(new TextBlock
        {
            Text = "页范围",
            Style = (Style)Application.Current.Resources["FormLabelTextStyle"]
        });
        content.Children.Add(rangeBox);
        content.Children.Add(pagesBox);
        content.Children.Add(notesCheck);
        content.Children.Add(hint);
        content.Children.Add(error);

        List<int>? selectedPages = null;
        var dialog = new ContentDialog
        {
            Title = "导出标注 PDF",
            Content = content,
            PrimaryButtonText = "导出",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot
        };

        dialog.PrimaryButtonClick += (_, args) =>
        {
            error.Visibility = Visibility.Collapsed;
            switch (rangeBox.SelectedIndex)
            {
                case 1:
                    selectedPages = [_currentPage];
                    break;
                case 2:
                    if (TryParsePageSelection(pagesBox.Text, totalPages, out var pages, out var problem))
                    {
                        selectedPages = pages;
                    }
                    else
                    {
                        selectedPages = null;
                        error.Text = problem;
                        error.Visibility = Visibility.Visible;
                        args.Cancel = true;
                    }

                    break;
                default:
                    selectedPages = null;
                    break;
            }
        };

        var result = await dialog.ShowAsync();
        if (result != ContentDialogResult.Primary)
        {
            return null;
        }

        return new ExportOptions(selectedPages, notesCheck.IsChecked != false);
    }

    /// <summary>
    /// Parses "1,3-5" style page lists against the document page count. Accepts ASCII and full-width
    /// commas / dashes; rejects out-of-range, reversed and empty ranges instead of clamping silently.
    /// </summary>
    private static bool TryParsePageSelection(string? input, int totalPages, out List<int>? pages, out string problem)
    {
        pages = null;
        problem = string.Empty;

        var text = input?.Trim();
        if (string.IsNullOrEmpty(text))
        {
            problem = "自定义页范围不能为空，例如 1,3-5。";
            return false;
        }

        var collected = new SortedSet<int>();
        var normalised = text
            .Replace('，', ',')
            .Replace('、', ',')
            .Replace('；', ',')
            .Replace(';', ',');
        foreach (var token in normalised.Split(',', StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries))
        {
            var cleaned = token.Replace('－', '-').Replace('—', '-').Replace('~', '-').Replace('～', '-');
            var dash = cleaned.IndexOf('-');
            if (dash < 0)
            {
                if (!int.TryParse(cleaned, NumberStyles.Integer, CultureInfo.InvariantCulture, out var single)
                    || single < 1
                    || single > totalPages)
                {
                    problem = $"「{token}」不是 1-{totalPages} 之间的页码。";
                    return false;
                }

                collected.Add(single);
                continue;
            }

            var fromText = cleaned[..dash].Trim();
            var toText = cleaned[(dash + 1)..].Trim();
            if (!int.TryParse(fromText, NumberStyles.Integer, CultureInfo.InvariantCulture, out var from)
                || !int.TryParse(toText, NumberStyles.Integer, CultureInfo.InvariantCulture, out var to)
                || from < 1
                || to > totalPages
                || from > to)
            {
                problem = $"「{token}」不是 1-{totalPages} 之间的有效区间，例如写成 3-5。";
                return false;
            }

            if (to - from > 2000)
            {
                problem = "一次导出的页码范围太大，请分成几次。";
                return false;
            }

            for (var page = from; page <= to; page++)
            {
                collected.Add(page);
            }
        }

        if (collected.Count == 0)
        {
            problem = "没有解析出任何页码，例如 1,3-5。";
            return false;
        }

        pages = collected.ToList();
        return true;
    }

    private static string FormatPageList(IReadOnlyList<int> pages)
    {
        if (pages.Count == 0)
        {
            return string.Empty;
        }

        var ordered = pages.Distinct().OrderBy(page => page).ToList();
        var parts = new List<string>();
        var start = ordered[0];
        var previous = start;
        for (var index = 1; index < ordered.Count; index++)
        {
            var current = ordered[index];
            if (current == previous + 1)
            {
                previous = current;
                continue;
            }

            parts.Add(start == previous ? start.ToString(CultureInfo.InvariantCulture) : $"{start}-{previous}");
            start = previous = current;
        }

        parts.Add(start == previous ? start.ToString(CultureInfo.InvariantCulture) : $"{start}-{previous}");
        return string.Join("、", parts);
    }

    private string DescribeError(Exception exception, string action) => exception switch
    {
        NativeCoreUnavailableException => "找不到原生核心 sciark_core.dll，标注功能不可用。",
        NativeCoreException core when IsUnavailable(core) =>
            $"内核版本较旧，需 0.11.0（{core.Code}）：{action}暂不可用；PDF 阅读与已有标注仍可正常使用。",
        NativeCoreException core when core.IsStorageError =>
            $"{action}失败：课题数据存储不可用（{core.Code}）。",
        NativeCoreException core when core.Code == "invalid_params" =>
            $"{action}被核心拒绝：几何或参数不合法（invalid_params）。",
        NativeCoreException core when core.Code == "not_found" =>
            $"{action}失败：课题、文献或草稿不存在（not_found）。",
        NativeCoreException core => $"{action}失败（{core.Code}）：{core.Message}",
        _ => $"{action}失败：{exception.Message}"
    };

    private static bool IsUnavailable(NativeCoreException exception) =>
        exception.Code is "unknown_method" or "method_not_found" or "not_impl" or "not_implemented";

    // ---------------------------------------------------------------------------------------
    // Pointer: drawing (highlight / ink / note) and editing (select / move / resize / erase)
    // ---------------------------------------------------------------------------------------

    private void OnCanvasPointerPressed(int page, Canvas canvas, PointerRoutedEventArgs e)
    {
        if (_tool == AnnotatorTool.None)
        {
            return;
        }

        var point = e.GetCurrentPoint(canvas).Position;
        switch (_tool)
        {
            case AnnotatorTool.Select:
                e.Handled = true;
                BeginSelectOrEdit(page, canvas, point, e);
                return;

            case AnnotatorTool.Eraser:
            {
                e.Handled = true;
                var hit = FindAnnotationAt(page, point, CanvasWidth(canvas), CanvasHeight(canvas));
                if (hit is null)
                {
                    ShowListState("这里没有标注，橡皮擦只在点中标注时生效。");
                    return;
                }

                _ = DeleteWithUndoAsync(hit, "已擦除这条标注，可用「撤销」找回。");
                return;
            }

            case AnnotatorTool.Note:
                e.Handled = true;
                _ = AddNoteAsync(page, canvas, point);
                return;
        }

        if (_saving || !canvas.CapturePointer(e.Pointer))
        {
            return;
        }

        _dragging = true;
        _dragCanvas = canvas;
        _dragPage = page;
        _dragStart = point;
        _currentPage = page;
        PageStateText.Text = $"当前：第 {page} 页";

        var brush = new SolidColorBrush(AnnotationListItem.ParseColor(_color));
        if (_tool == AnnotatorTool.Highlight)
        {
            _liveRect = new Rectangle
            {
                Width = 0,
                Height = 0,
                Fill = brush,
                Opacity = HighlightOpacity,
                StrokeThickness = 1
            };
            Canvas.SetLeft(_liveRect, point.X);
            Canvas.SetTop(_liveRect, point.Y);
            canvas.Children.Add(_liveRect);
        }
        else if (_tool == AnnotatorTool.Ink)
        {
            _strokePoints = [point];
            _liveStroke = new Polyline
            {
                Stroke = brush,
                StrokeThickness = Math.Max(1.5, InkWidth * CanvasWidth(canvas)),
                StrokeLineJoin = PenLineJoin.Round,
                StrokeStartLineCap = PenLineCap.Round,
                StrokeEndLineCap = PenLineCap.Round
            };
            _liveStroke.Points.Add(point);
            canvas.Children.Add(_liveStroke);
        }

        e.Handled = true;
    }

    private void OnCanvasPointerMoved(Canvas canvas, PointerRoutedEventArgs e)
    {
        if (_editing && _dragCanvas == canvas)
        {
            ApplyEditDrag(e.GetCurrentPoint(canvas).Position);
            e.Handled = true;
            return;
        }

        if (!_dragging || _dragCanvas != canvas)
        {
            return;
        }

        var point = e.GetCurrentPoint(canvas).Position;
        if (_tool == AnnotatorTool.Highlight && _liveRect is not null)
        {
            var x = Math.Min(_dragStart.X, point.X);
            var y = Math.Min(_dragStart.Y, point.Y);
            _liveRect.Width = Math.Abs(point.X - _dragStart.X);
            _liveRect.Height = Math.Abs(point.Y - _dragStart.Y);
            Canvas.SetLeft(_liveRect, x);
            Canvas.SetTop(_liveRect, y);
        }
        else if (_tool == AnnotatorTool.Ink && _liveStroke is not null && _strokePoints is not null)
        {
            var last = _strokePoints[^1];
            if (Math.Abs(point.X - last.X) + Math.Abs(point.Y - last.Y) < 1.2)
            {
                return;
            }

            _strokePoints.Add(point);
            _liveStroke.Points.Add(point);
        }

        e.Handled = true;
    }

    private async void OnCanvasPointerReleased(Canvas canvas, PointerRoutedEventArgs e)
    {
        if (_editing && _dragCanvas == canvas)
        {
            e.Handled = true;
            await EndEditAsync(canvas, e);
            return;
        }

        if (!_dragging || _dragCanvas != canvas)
        {
            return;
        }

        _dragging = false;
        canvas.ReleasePointerCapture(e.Pointer);
        var visual = _liveRect as FrameworkElement ?? _liveStroke;
        var tool = _tool;
        var page = _dragPage;
        var start = _dragStart;
        var end = e.GetCurrentPoint(canvas).Position;
        var points = _strokePoints;

        _liveRect = null;
        _liveStroke = null;
        _strokePoints = null;
        _dragCanvas = null;

        var width = CanvasWidth(canvas);
        var height = CanvasHeight(canvas);

        if (tool == AnnotatorTool.Highlight)
        {
            var rect = new AnnotationRect
            {
                X = Math.Clamp(Math.Min(start.X, end.X) / width, 0, 1),
                Y = Math.Clamp(Math.Min(start.Y, end.Y) / height, 0, 1),
                W = Math.Clamp(Math.Abs(end.X - start.X) / width, 0, 1),
                H = Math.Clamp(Math.Abs(end.Y - start.Y) / height, 0, 1)
            };
            if (rect.W * rect.H < MinimumNormalizedArea)
            {
                if (visual is not null)
                {
                    canvas.Children.Remove(visual);
                }

                ShowListState("这一笔太小了，没有保存；按住拖动出一块区域再松开。");
                return;
            }

            var stored = await SaveToCoreAsync(new PaperAnnotation
            {
                Page = page,
                Kind = "highlight",
                Color = _color,
                Opacity = HighlightOpacity,
                Rect = rect,
                Quads = [rect]
            }, canvas, visual);

            if (stored is not null)
            {
                PushOperation(EditKind.Add, null, CloneAnnotation(stored));
                SelectAnnotation(FindById(stored.Id));
            }

            e.Handled = true;
            return;
        }

        if (tool == AnnotatorTool.Ink)
        {
            if (points is not { Count: >= 2 })
            {
                if (visual is not null)
                {
                    canvas.Children.Remove(visual);
                }

                ShowListState("墨迹至少需要两个点，这一笔没有保存。");
                return;
            }

            var stored = await SaveToCoreAsync(new PaperAnnotation
            {
                Page = page,
                Kind = "ink",
                Color = _color,
                Opacity = 1,
                StrokeWidth = InkWidth,
                Points = points
                    .Select(point => new AnnotationPoint
                    {
                        X = Math.Clamp(point.X / width, 0, 1),
                        Y = Math.Clamp(point.Y / height, 0, 1)
                    })
                    .ToList()
            }, canvas, visual);

            if (stored is not null)
            {
                PushOperation(EditKind.Add, null, CloneAnnotation(stored));
            }
        }

        e.Handled = true;
    }

    private void CancelDrag(Canvas canvas)
    {
        if (_editing && _dragCanvas == canvas)
        {
            ClearEditState();
            RenderAllAnnotations();
            return;
        }

        if (!_dragging || _dragCanvas != canvas)
        {
            return;
        }

        ClearDragState();
    }

    private void ClearDragState()
    {
        if (_liveRect is not null)
        {
            _dragCanvas?.Children.Remove(_liveRect);
        }

        if (_liveStroke is not null)
        {
            _dragCanvas?.Children.Remove(_liveStroke);
        }

        _liveRect = null;
        _liveStroke = null;
        _strokePoints = null;
        _dragCanvas = null;
        _dragging = false;
    }

    private async Task AddNoteAsync(int page, Canvas canvas, Point point)
    {
        if (_saving)
        {
            return;
        }

        var input = new TextBox
        {
            PlaceholderText = "这一页的备注，例如「方法部分需要复核」",
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            Height = 104
        };

        var dialog = new ContentDialog
        {
            Title = $"第 {page} 页备注",
            Content = input,
            PrimaryButtonText = "保存",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot
        };

        var result = await dialog.ShowAsync();
        if (result != ContentDialogResult.Primary || string.IsNullOrWhiteSpace(input.Text))
        {
            return;
        }

        var width = CanvasWidth(canvas);
        var height = CanvasHeight(canvas);
        var rect = new AnnotationRect
        {
            X = Math.Clamp(point.X / width - NoteWidth / 2, 0, Math.Max(0, 1 - NoteWidth)),
            Y = Math.Clamp(point.Y / height - NoteHeight / 2, 0, Math.Max(0, 1 - NoteHeight)),
            W = NoteWidth,
            H = NoteHeight
        };
        var stored = await SaveToCoreAsync(new PaperAnnotation
        {
            Page = page,
            Kind = "note",
            Color = _color,
            Opacity = 1,
            Rect = rect,
            Note = input.Text.Trim()
        }, canvas, null);

        if (stored is not null)
        {
            PushOperation(EditKind.Add, null, CloneAnnotation(stored));
            SelectAnnotation(FindById(stored.Id));
        }
    }

    // ---------------------------------------------------------------------------------------
    // Selection and in-place editing
    // ---------------------------------------------------------------------------------------

    private void BeginSelectOrEdit(int page, Canvas canvas, Point point, PointerRoutedEventArgs e)
    {
        var width = CanvasWidth(canvas);
        var height = CanvasHeight(canvas);

        // Grabbing a corner of the current selection wins over selecting whatever is underneath.
        if (_selected is not null
            && _selected.Page == page
            && IsResizable(_selected)
            && TryGetCorner(_selected, point, width, height, out var corner))
        {
            StartEditDrag(page, canvas, point, e, EditDragMode.Resize, corner);
            return;
        }

        var hit = FindAnnotationAt(page, point, width, height);
        if (hit is null)
        {
            if (_selected is not null)
            {
                SelectAnnotation(null);
                ShowListState("已取消选中。点击标注可以选中并拖动。");
            }
            else
            {
                ShowListState("没有点中标注。选中一条标注后可以拖动、改色或编辑备注。");
            }

            return;
        }

        SelectAnnotation(hit);
        ShowListState(_selected is null
            ? "已选中标注。"
            : $"已选中{AnnotationListItem.KindText(_selected.Kind)}（第 {_selected.Page} 页）：拖动移动"
              + (IsResizable(_selected) ? "，拖四角缩放" : string.Empty)
              + "，顶部可以改色或编辑备注。");
        StartEditDrag(page, canvas, point, e, EditDragMode.Move, -1);
    }

    private void StartEditDrag(int page, Canvas canvas, Point point, PointerRoutedEventArgs e, EditDragMode mode, int corner)
    {
        if (_selected is null || _saving)
        {
            return;
        }

        if (!canvas.CapturePointer(e.Pointer))
        {
            return;
        }

        _editing = true;
        _editDragMode = mode;
        _resizeCorner = corner;
        _editStart = point;
        _editOriginal = CloneAnnotation(_selected);
        _dragDraft = CloneAnnotation(_selected);
        _dragCanvas = canvas;
        _dragPage = page;
        _dragStart = point;
        _editDirty = false;
        _currentPage = page;
        PageStateText.Text = $"当前：第 {page} 页";
        e.Handled = true;
    }

    private void ApplyEditDrag(Point point)
    {
        if (_dragDraft is null || _editOriginal is null || _dragCanvas is null)
        {
            return;
        }

        var width = CanvasWidth(_dragCanvas);
        var height = CanvasHeight(_dragCanvas);
        if (_editDragMode == EditDragMode.Move)
        {
            ApplyMove(_editOriginal, _dragDraft, (point.X - _editStart.X) / width, (point.Y - _editStart.Y) / height);
        }
        else
        {
            ApplyResize(_editOriginal, _dragDraft, point.X / width, point.Y / height);
        }

        _editDirty = true;
        RenderAllAnnotations();
    }

    private static void ApplyMove(PaperAnnotation original, PaperAnnotation draft, double dx, double dy)
    {
        if (original.Points is { Count: > 0 } points)
        {
            var minX = points.Min(point => point.X);
            var maxX = points.Max(point => point.X);
            var minY = points.Min(point => point.Y);
            var maxY = points.Max(point => point.Y);
            dx = Math.Clamp(dx, -minX, 1 - maxX);
            dy = Math.Clamp(dy, -minY, 1 - maxY);

            draft.Points = points
                .Select(point => new AnnotationPoint
                {
                    X = Math.Clamp(point.X + dx, 0, 1),
                    Y = Math.Clamp(point.Y + dy, 0, 1)
                })
                .ToList();

            if (original.Rect is not null)
            {
                draft.Rect = new AnnotationRect
                {
                    X = Math.Clamp(original.Rect.X + dx, 0, 1),
                    Y = Math.Clamp(original.Rect.Y + dy, 0, 1),
                    W = original.Rect.W,
                    H = original.Rect.H
                };
            }

            return;
        }

        if (original.Rect is null)
        {
            return;
        }

        dx = Math.Clamp(dx, -original.Rect.X, 1 - (original.Rect.X + original.Rect.W));
        dy = Math.Clamp(dy, -original.Rect.Y, 1 - (original.Rect.Y + original.Rect.H));

        draft.Rect = new AnnotationRect
        {
            X = Math.Max(0, original.Rect.X + dx),
            Y = Math.Max(0, original.Rect.Y + dy),
            W = original.Rect.W,
            H = original.Rect.H
        };

        if (original.Quads is { Count: > 0 } quads)
        {
            draft.Quads = quads
                .Select(quad => new AnnotationRect
                {
                    X = Math.Max(0, quad.X + dx),
                    Y = Math.Max(0, quad.Y + dy),
                    W = quad.W,
                    H = quad.H
                })
                .ToList();
        }
    }

    private void ApplyResize(PaperAnnotation original, PaperAnnotation draft, double pointerX, double pointerY)
    {
        if (original.Rect is null)
        {
            return;
        }

        var x0 = original.Rect.X;
        var y0 = original.Rect.Y;
        var x1 = original.Rect.X + original.Rect.W;
        var y1 = original.Rect.Y + original.Rect.H;

        var px = Math.Clamp(pointerX, 0, 1);
        var py = Math.Clamp(pointerY, 0, 1);
        switch (_resizeCorner)
        {
            case 0: // top-left, the opposite corner stays put
                x0 = px;
                y0 = py;
                break;
            case 1: // top-right
                x1 = px;
                y0 = py;
                break;
            case 2: // bottom-left
                x0 = px;
                y1 = py;
                break;
            case 3: // bottom-right
                x1 = px;
                y1 = py;
                break;
            default:
                return;
        }

        var left = Math.Max(0, Math.Min(x0, x1));
        var right = Math.Min(1, Math.Max(x0, x1));
        var top = Math.Max(0, Math.Min(y0, y1));
        var bottom = Math.Min(1, Math.Max(y0, y1));
        if (right - left < 0.01 || bottom - top < 0.01)
        {
            return;
        }

        var rect = new AnnotationRect
        {
            X = left,
            Y = top,
            W = right - left,
            H = bottom - top
        };
        draft.Rect = rect;
        if (draft.Quads is { Count: > 0 })
        {
            draft.Quads = [rect];
        }
    }

    private async Task EndEditAsync(Canvas canvas, PointerRoutedEventArgs e)
    {
        _editing = false;
        canvas.ReleasePointerCapture(e.Pointer);

        var draft = _dragDraft;
        var original = _editOriginal;
        var dirty = _editDirty;
        var mode = _editDragMode;
        ClearEditState();

        if (draft is null || original is null || !dirty)
        {
            RenderAllAnnotations();
            return;
        }

        var label = mode == EditDragMode.Move ? "移动" : "缩放";
        var stored = await SaveToCoreAsync(draft, null, null, $"已{label}{AnnotationListItem.KindText(draft.Kind)}（第 {draft.Page} 页）。");
        if (stored is null)
        {
            RenderAllAnnotations();
            SelectAnnotation(FindById(original.Id));
            return;
        }

        PushOperation(EditKind.Update, CloneAnnotation(original), CloneAnnotation(stored));
        SelectAnnotation(FindById(stored.Id));
    }

    private void ClearEditState()
    {
        _editing = false;
        _editDragMode = EditDragMode.None;
        _resizeCorner = -1;
        _editOriginal = null;
        _dragDraft = null;
        _editDirty = false;
        _dragCanvas = null;
    }

    private void SelectAnnotation(PaperAnnotation? annotation)
    {
        _selected = annotation;
        RenderAllAnnotations();
        UpdateSelectionState();
    }

    private void UpdateSelectionState()
    {
        if (_selected is null)
        {
            SelectionStateText.Text = _annotationsUnavailable ? "核心没有标注契约。" : "未选中标注。";
            EditNoteButton.IsEnabled = false;
            return;
        }

        var item = new AnnotationListItem(_selected);
        SelectionStateText.Text = $"已选中：{item.KindLabel} · 第 {_selected.Page} 页 · {item.Summary}";
        EditNoteButton.IsEnabled = !_annotationsUnavailable;
    }

    private static bool IsResizable(PaperAnnotation annotation) =>
        annotation.Kind?.Trim().ToLowerInvariant() is "rect" or "highlight";

    private static bool IsInk(PaperAnnotation annotation) =>
        string.Equals(annotation.Kind?.Trim(), "ink", StringComparison.OrdinalIgnoreCase);

    /// <summary>
    /// Topmost annotation under <paramref name="point"/> on one page, using the same geometry the
    /// visuals are drawn from. Ink strokes need a distance test so a thin line can be grabbed without
    /// selecting a nearby rectangle that merely contains the point.
    /// </summary>
    private PaperAnnotation? FindAnnotationAt(int page, Point point, double width, double height)
    {
        for (var index = _annotations.Count - 1; index >= 0; index--)
        {
            var annotation = _annotations[index];
            if (annotation.Page != page)
            {
                continue;
            }

            var bounds = BoundsOf(annotation, width, height);
            var expanded = new Rect(
                bounds.X - HitTolerancePx,
                bounds.Y - HitTolerancePx,
                bounds.Width + (HitTolerancePx * 2),
                bounds.Height + (HitTolerancePx * 2));
            if (!expanded.Contains(point))
            {
                continue;
            }

            if (IsInk(annotation) && !InkHit(annotation, point, width, height))
            {
                continue;
            }

            return annotation;
        }

        return null;
    }

    private static bool InkHit(PaperAnnotation annotation, Point point, double width, double height)
    {
        if (annotation.Points is not { Count: >= 2 } points)
        {
            return true;
        }

        var tolerance = Math.Max(6, (annotation.StrokeWidth > 0 ? annotation.StrokeWidth : InkWidth) * width + 4);
        for (var index = 1; index < points.Count; index++)
        {
            var a = new Point(points[index - 1].X * width, points[index - 1].Y * height);
            var b = new Point(points[index].X * width, points[index].Y * height);
            if (DistanceToSegment(point, a, b) <= tolerance)
            {
                return true;
            }
        }

        return false;
    }

    private static double DistanceToSegment(Point point, Point a, Point b)
    {
        var dx = b.X - a.X;
        var dy = b.Y - a.Y;
        var lengthSquared = (dx * dx) + (dy * dy);
        if (lengthSquared < 0.0001)
        {
            return Math.Sqrt(((point.X - a.X) * (point.X - a.X)) + ((point.Y - a.Y) * (point.Y - a.Y)));
        }

        var t = Math.Clamp(((point.X - a.X) * dx) + ((point.Y - a.Y) * dy) / lengthSquared, 0, 1);
        var projectionX = a.X + (t * dx);
        var projectionY = a.Y + (t * dy);
        return Math.Sqrt(((point.X - projectionX) * (point.X - projectionX)) + ((point.Y - projectionY) * (point.Y - projectionY)));
    }

    private static Rect BoundsOf(PaperAnnotation annotation, double width, double height)
    {
        if (annotation.Points is { Count: > 0 } points)
        {
            var minX = points.Min(point => point.X) * width;
            var maxX = points.Max(point => point.X) * width;
            var minY = points.Min(point => point.Y) * height;
            var maxY = points.Max(point => point.Y) * height;
            return new Rect(minX, minY, Math.Max(1, maxX - minX), Math.Max(1, maxY - minY));
        }

        var rect = annotation.Rect ?? new AnnotationRect();
        return new Rect(rect.X * width, rect.Y * height, Math.Max(1, rect.W * width), Math.Max(1, rect.H * height));
    }

    private static bool TryGetCorner(PaperAnnotation annotation, Point point, double width, double height, out int corner)
    {
        corner = -1;
        if (annotation.Rect is null)
        {
            return false;
        }

        var bounds = BoundsOf(annotation, width, height);
        var corners = new[]
        {
            new Point(bounds.X, bounds.Y),
            new Point(bounds.X + bounds.Width, bounds.Y),
            new Point(bounds.X, bounds.Y + bounds.Height),
            new Point(bounds.X + bounds.Width, bounds.Y + bounds.Height)
        };

        for (var index = 0; index < corners.Length; index++)
        {
            var distance = Math.Sqrt(
                ((point.X - corners[index].X) * (point.X - corners[index].X))
                + ((point.Y - corners[index].Y) * (point.Y - corners[index].Y)));
            if (distance > CornerGrabPx)
            {
                continue;
            }

            corner = index;
            return true;
        }

        return false;
    }

    private static PaperAnnotation CloneAnnotation(PaperAnnotation source) => new()
    {
        Id = source.Id,
        PaperId = source.PaperId,
        Page = source.Page,
        Kind = source.Kind,
        Color = source.Color,
        Opacity = source.Opacity,
        StrokeWidth = source.StrokeWidth,
        Note = source.Note,
        Quote = source.Quote,
        CreatedAt = source.CreatedAt,
        UpdatedAt = source.UpdatedAt,
        Rect = source.Rect is null
            ? null
            : new AnnotationRect { X = source.Rect.X, Y = source.Rect.Y, W = source.Rect.W, H = source.Rect.H },
        Quads = source.Quads?.Select(quad => new AnnotationRect
        {
            X = quad.X,
            Y = quad.Y,
            W = quad.W,
            H = quad.H
        }).ToList(),
        Points = source.Points?.Select(point => new AnnotationPoint { X = point.X, Y = point.Y }).ToList()
    };

    // ---------------------------------------------------------------------------------------
    // Annotation visuals
    // ---------------------------------------------------------------------------------------

    private void RenderAllAnnotations()
    {
        foreach (var canvas in _canvases.Values)
        {
            canvas.Children.Clear();
        }

        foreach (var annotation in _annotations)
        {
            if (!_canvases.TryGetValue(annotation.Page, out var canvas))
            {
                continue;
            }

            // While a drag is in flight the draft (not the stored record) is what the page shows.
            var effective = _dragDraft is not null && annotation.Id == _dragDraft.Id ? _dragDraft : annotation;
            AddAnnotationVisual(canvas, effective);
            if (_selected is not null && effective.Id == _selected.Id)
            {
                AddSelectionAdornment(canvas, effective);
            }
        }
    }

    private FrameworkElement AddAnnotationVisual(Canvas canvas, PaperAnnotation annotation)
    {
        var width = CanvasWidth(canvas);
        var height = CanvasHeight(canvas);
        var color = AnnotationListItem.ParseColor(annotation.Color);
        var brush = new SolidColorBrush(color);
        var opacity = Math.Clamp(annotation.Opacity <= 0 ? 1 : annotation.Opacity, 0.05, 1);

        FrameworkElement visual;
        switch (annotation.Kind?.Trim().ToLowerInvariant())
        {
            case "ink" when annotation.Points is { Count: >= 2 }:
            {
                var stroke = new Polyline
                {
                    Stroke = brush,
                    StrokeThickness = Math.Max(1.2, (annotation.StrokeWidth > 0 ? annotation.StrokeWidth : InkWidth) * width),
                    StrokeLineJoin = PenLineJoin.Round,
                    StrokeStartLineCap = PenLineCap.Round,
                    StrokeEndLineCap = PenLineCap.Round,
                    Opacity = opacity
                };
                foreach (var point in annotation.Points!)
                {
                    stroke.Points.Add(new Point(point.X * width, point.Y * height));
                }

                visual = stroke;
                break;
            }

            case "note":
            {
                var rect = annotation.Rect ?? new AnnotationRect { X = 0.02, Y = 0.02, W = NoteWidth, H = NoteHeight };
                var marker = new Ellipse
                {
                    Width = 15,
                    Height = 15,
                    Fill = brush,
                    Stroke = new SolidColorBrush(Colors.White),
                    StrokeThickness = 1.4,
                    Opacity = opacity
                };
                Canvas.SetLeft(marker, rect.X * width);
                Canvas.SetTop(marker, rect.Y * height);
                visual = marker;
                break;
            }

            case "rect":
            {
                var rect = annotation.Rect ?? new AnnotationRect();
                var box = new Rectangle
                {
                    Width = Math.Max(2, rect.W * width),
                    Height = Math.Max(2, rect.H * height),
                    Stroke = brush,
                    StrokeThickness = 2,
                    Opacity = opacity,
                    Fill = new SolidColorBrush(Colors.Transparent)
                };
                Canvas.SetLeft(box, rect.X * width);
                Canvas.SetTop(box, rect.Y * height);
                visual = box;
                break;
            }

            default:
            {
                var rect = annotation.Rect ?? new AnnotationRect();
                var highlight = new Rectangle
                {
                    Width = Math.Max(2, rect.W * width),
                    Height = Math.Max(2, rect.H * height),
                    Fill = brush,
                    Opacity = opacity,
                    StrokeThickness = 0
                };
                Canvas.SetLeft(highlight, rect.X * width);
                Canvas.SetTop(highlight, rect.Y * height);
                visual = highlight;
                break;
            }
        }

        visual.Tag = annotation.Id;
        var summary = new AnnotationListItem(annotation);
        ToolTipService.SetToolTip(visual, $"{summary.KindLabel} · {summary.Summary}\n用「选择 / 编辑」单击选中，拖动移动");
        canvas.Children.Add(visual);
        return visual;
    }

    /// <summary>
    /// Dashed outline (plus four resize handles for rectangles) for the selected annotation. The
    /// adornment is not hit-testable: pointer input still goes to the page canvas underneath.
    /// </summary>
    private void AddSelectionAdornment(Canvas canvas, PaperAnnotation annotation)
    {
        var width = CanvasWidth(canvas);
        var height = CanvasHeight(canvas);
        var bounds = BoundsOf(annotation, width, height);
        var inkBrush = (Brush)Application.Current.Resources["InkBrush"];

        var outline = new Rectangle
        {
            Width = Math.Max(4, bounds.Width + 6),
            Height = Math.Max(4, bounds.Height + 6),
            Stroke = inkBrush,
            StrokeThickness = 1.2,
            StrokeDashArray = new DoubleCollection { 3, 2 },
            Fill = new SolidColorBrush(Colors.Transparent),
            IsHitTestVisible = false
        };
        Canvas.SetLeft(outline, Math.Max(0, bounds.X - 3));
        Canvas.SetTop(outline, Math.Max(0, bounds.Y - 3));
        canvas.Children.Add(outline);

        if (!IsResizable(annotation))
        {
            return;
        }

        var corners = new[]
        {
            new Point(bounds.X, bounds.Y),
            new Point(bounds.X + bounds.Width, bounds.Y),
            new Point(bounds.X, bounds.Y + bounds.Height),
            new Point(bounds.X + bounds.Width, bounds.Y + bounds.Height)
        };
        foreach (var corner in corners)
        {
            var handle = new Rectangle
            {
                Width = CornerHandlePx,
                Height = CornerHandlePx,
                Fill = new SolidColorBrush(Colors.White),
                Stroke = inkBrush,
                StrokeThickness = 1.2,
                IsHitTestVisible = false
            };
            Canvas.SetLeft(handle, corner.X - (CornerHandlePx / 2));
            Canvas.SetTop(handle, corner.Y - (CornerHandlePx / 2));
            canvas.Children.Add(handle);
        }
    }

    // ---------------------------------------------------------------------------------------
    // List panel
    // ---------------------------------------------------------------------------------------

    private void RefreshGroups()
    {
        Groups.Clear();
        foreach (var group in _annotations
                     .GroupBy(annotation => annotation.Page)
                     .OrderBy(grouping => grouping.Key))
        {
            Groups.Add(new AnnotationGroup(group.Key, group.Select(annotation => new AnnotationListItem(annotation))));
        }

        if (Groups.Count == 0)
        {
            ShowListState(_annotationsUnavailable
                ? "当前核心没有标注契约，暂时无法列出标注。"
                : "还没有标注。选择荧光笔或墨迹，在页面上按住拖动即可。");
        }
        else
        {
            ListStateText.Visibility = Visibility.Collapsed;
        }
    }

    private void UpdateAnnotationSummary()
    {
        AnnotationCountText.Text = $"{_annotations.Count} 条";
        UndoButton.IsEnabled = !_annotationsUnavailable && _undoStack.Count > 0;
        RedoButton.IsEnabled = !_annotationsUnavailable && _redoStack.Count > 0;
        ClearPageButton.IsEnabled = _annotations.Count > 0 && !_annotationsUnavailable;
    }

    private void ShowListState(string message)
    {
        ListStateText.Text = message;
        ListStateText.Visibility = Visibility.Visible;
    }

    private void ShowNotice(string message)
    {
        NoticeText.Text = message;
        NoticeBorder.Visibility = Visibility.Visible;
    }

    private void HideNotice()
    {
        NoticeBorder.Visibility = Visibility.Collapsed;
    }

    private void ShowReaderState(string message)
    {
        ReaderStateText.Text = message;
        ReaderStatePanel.Visibility = Visibility.Visible;
        PageScroll.Visibility = Visibility.Collapsed;
    }

    private void SetDrawingEnabled(bool enabled)
    {
        HighlighterButton.IsEnabled = enabled;
        InkButton.IsEnabled = enabled;
        NoteButton.IsEnabled = enabled;
        SelectButton.IsEnabled = enabled;
        EraserButton.IsEnabled = enabled;
        ColorBox.IsEnabled = enabled;
        UndoButton.IsEnabled = enabled && _undoStack.Count > 0;
        RedoButton.IsEnabled = enabled && _redoStack.Count > 0;
        EditNoteButton.IsEnabled = enabled && _selected is not null;
        ClearPageButton.IsEnabled = enabled && _annotations.Count > 0;
        ExportButton.IsEnabled = enabled;
    }

    private double CanvasWidth(Canvas canvas) => canvas.Width > 0 ? canvas.Width : _renderWidth;

    private double CanvasHeight(Canvas canvas) => canvas.Height > 0 ? canvas.Height : 1;

    // ---------------------------------------------------------------------------------------
    // Tooling
    // ---------------------------------------------------------------------------------------

    private void SetTool(AnnotatorTool tool)
    {
        _tool = tool;
        if (tool != AnnotatorTool.Select && tool != AnnotatorTool.Eraser)
        {
            // Leaving the edit tools drops the selection so the adornment does not linger.
            if (_selected is not null)
            {
                _selected = null;
                RenderAllAnnotations();
                UpdateSelectionState();
            }
        }

        ApplyToolHitTesting();
        UpdateToolButtons();
        ToolStateText.Text = tool switch
        {
            AnnotatorTool.Select =>
                "选择 / 编辑：单击选中标注（虚线框），拖动移动；矩形与高亮可以拖四角缩放，顶部可以改色、编辑备注。",
            AnnotatorTool.Highlight => "荧光笔：在页面上按住拖动，松开后立即保存到 NativeCore。",
            AnnotatorTool.Ink => "墨迹：按住拖动绘制一笔，松开后保存；保存失败会回滚这一笔。",
            AnnotatorTool.Note => "备注：在页面上点一下，输入文字后保存为一条备注标注。",
            AnnotatorTool.Eraser => "橡皮擦：点击已有标注即可删除；误删可以用「撤销」找回。",
            _ => "阅读模式：页面可以正常滚动；选择画笔后才能在页面上标注。"
        };
    }

    private void ApplyToolHitTesting()
    {
        var armed = _tool != AnnotatorTool.None;
        foreach (var canvas in _canvases.Values)
        {
            canvas.IsHitTestVisible = armed;
        }
    }

    private void UpdateToolButtons()
    {
        var active = (Brush)Application.Current.Resources["PineSoftBrush"];
        var idle = (Brush)Application.Current.Resources["TransparentBrush"];
        ReadButton.Background = _tool == AnnotatorTool.None ? active : idle;
        SelectButton.Background = _tool == AnnotatorTool.Select ? active : idle;
        HighlighterButton.Background = _tool == AnnotatorTool.Highlight ? active : idle;
        InkButton.Background = _tool == AnnotatorTool.Ink ? active : idle;
        NoteButton.Background = _tool == AnnotatorTool.Note ? active : idle;
        EraserButton.Background = _tool == AnnotatorTool.Eraser ? active : idle;
    }

    private void OnToolClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string tag } || _annotationsUnavailable)
        {
            return;
        }

        SetTool(tag switch
        {
            "select" => AnnotatorTool.Select,
            "highlight" => AnnotatorTool.Highlight,
            "ink" => AnnotatorTool.Ink,
            "note" => AnnotatorTool.Note,
            "eraser" => AnnotatorTool.Eraser,
            _ => AnnotatorTool.None
        });
    }

    private async void OnColorChanged(object sender, SelectionChangedEventArgs e)
    {
        if (ColorBox.SelectedItem is ComboBoxItem { Tag: string hex })
        {
            _color = hex;
        }

        // Picking a colour with a selection active recolours it in place (M3.4 "改色").
        if (_selected is not null && !_annotationsUnavailable && !_saving)
        {
            await ApplyColorToSelectionAsync(_color);
        }
    }

    private async Task ApplyColorToSelectionAsync(string hex)
    {
        var current = _selected;
        if (current is null || string.Equals(current.Color, hex, StringComparison.OrdinalIgnoreCase))
        {
            return;
        }

        var draft = CloneAnnotation(current);
        draft.Color = hex;
        var stored = await SaveToCoreAsync(draft, null, null, $"已把选中的{AnnotationListItem.KindText(draft.Kind)}改成 {hex}。");
        if (stored is null)
        {
            SelectAnnotation(FindById(current.Id));
            return;
        }

        PushOperation(EditKind.Update, CloneAnnotation(current), CloneAnnotation(stored));
        SelectAnnotation(FindById(stored.Id));
    }

    private async void OnEditNoteClick(object sender, RoutedEventArgs e)
    {
        await EditNoteAsync();
    }

    /// <summary>Dialog that edits the note and quote of the selected annotation (M3.4).</summary>
    private async Task EditNoteAsync()
    {
        var current = _selected;
        if (current is null)
        {
            ShowListState("先选中一条标注，再编辑备注。");
            return;
        }

        var noteBox = new TextBox
        {
            Text = current.Note ?? string.Empty,
            PlaceholderText = "备注文本，留空表示清除备注",
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            Height = 88
        };

        var quoteBox = new TextBox
        {
            Text = current.Quote ?? string.Empty,
            PlaceholderText = "引用原文（可选）",
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            Height = 64
        };

        var content = new StackPanel { Spacing = 4 };
        content.Children.Add(new TextBlock
        {
            Text = $"第 {current.Page} 页 · {AnnotationListItem.KindText(current.Kind)}",
            Style = (Style)Application.Current.Resources["CaptionTextStyle"]
        });
        content.Children.Add(new TextBlock
        {
            Text = "备注",
            Margin = new Thickness(0, 6, 0, 0),
            Style = (Style)Application.Current.Resources["FormLabelTextStyle"]
        });
        content.Children.Add(noteBox);
        content.Children.Add(new TextBlock
        {
            Text = "引用原文",
            Margin = new Thickness(0, 6, 0, 0),
            Style = (Style)Application.Current.Resources["FormLabelTextStyle"]
        });
        content.Children.Add(quoteBox);

        var dialog = new ContentDialog
        {
            Title = "编辑标注备注",
            Content = content,
            PrimaryButtonText = "保存",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary,
            XamlRoot = XamlRoot
        };

        if (await dialog.ShowAsync() != ContentDialogResult.Primary)
        {
            return;
        }

        var note = noteBox.Text.Trim();
        var quote = quoteBox.Text.Trim();
        var draft = CloneAnnotation(current);
        draft.Note = note.Length == 0 ? null : note;
        draft.Quote = quote.Length == 0 ? null : quote;

        var stored = await SaveToCoreAsync(draft, null, null, "已更新这条标注的备注。");
        if (stored is null)
        {
            SelectAnnotation(FindById(current.Id));
            return;
        }

        PushOperation(EditKind.Update, CloneAnnotation(current), CloneAnnotation(stored));
        SelectAnnotation(FindById(stored.Id));
    }

    private async void OnClearPageClick(object sender, RoutedEventArgs e)
    {
        await ClearPageAsync(_currentPage);
    }

    private async Task ClearPageAsync(int page)
    {
        var targets = _annotations.Where(annotation => annotation.Page == page).ToList();
        if (targets.Count == 0)
        {
            ShowListState($"第 {page} 页没有标注。");
            return;
        }

        if (_annotationsUnavailable)
        {
            ShowListState("当前核心没有标注契约，无法清空标注。");
            return;
        }

        ShowListState($"正在清空第 {page} 页的 {targets.Count} 条标注…");
        var removed = 0;
        foreach (var target in targets)
        {
            if (string.IsNullOrWhiteSpace(target.Id))
            {
                continue;
            }

            if (await DeleteFromCoreAsync(target.Id))
            {
                PushOperation(EditKind.Delete, CloneAnnotation(target), null);
                removed++;
            }
        }

        await LoadAnnotationsAsync();
        ShowListState(removed == targets.Count
            ? $"第 {page} 页的 {removed} 条标注已删除，可以用「撤销」逐条找回。"
            : $"第 {page} 页删除了 {removed}/{targets.Count} 条标注，其余没有成功，列表已刷新。");
    }

    private async void OnClearGroupClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string pageTag }
            && int.TryParse(pageTag, NumberStyles.Integer, CultureInfo.InvariantCulture, out var page))
        {
            await ClearPageAsync(page);
        }
    }

    private void OnJumpToPageClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string pageTag }
            && int.TryParse(pageTag, NumberStyles.Integer, CultureInfo.InvariantCulture, out var page))
        {
            JumpToPage(page);
        }
    }

    private void OnSelectAnnotationClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string id })
        {
            return;
        }

        var annotation = FindById(id);
        if (annotation is null)
        {
            return;
        }

        if (_tool != AnnotatorTool.Select)
        {
            SetTool(AnnotatorTool.Select);
        }

        JumpToPage(annotation.Page);
        SelectAnnotation(annotation);
    }

    private void JumpToPage(int page)
    {
        if (!_pageHosts.TryGetValue(page, out var host))
        {
            return;
        }

        try
        {
            var offset = host.TransformToVisual(PageHost).TransformPoint(new Point(0, 0)).Y;
            PageScroll.ChangeView(null, Math.Max(0, offset - 10), null, false);
        }
        catch (Exception)
        {
            // The page may not be laid out yet; the offset is best-effort.
        }

        _currentPage = page;
        PageStateText.Text = _document is not null
            ? $"当前：第 {page} 页 · 共 {_document.PageCount} 页"
            : $"当前：第 {page} 页";
    }

    private async void OnDeleteAnnotationClick(object sender, RoutedEventArgs e)
    {
        if (sender is not FrameworkElement { Tag: string id })
        {
            return;
        }

        var annotation = FindById(id);
        if (annotation is not null)
        {
            await DeleteWithUndoAsync(annotation, "已删除这条标注，可以用「撤销」找回。");
            return;
        }

        if (await DeleteFromCoreAsync(id))
        {
            ShowListState("已删除这条标注。");
        }
    }

    private async void OnRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadAnnotationsAsync();
        ShowListState("标注列表已刷新。");
    }

    private void OnPageScrollViewChanged(object sender, ScrollViewerViewChangedEventArgs e)
    {
        if (_pageHosts.Count == 0)
        {
            return;
        }

        var offset = PageScroll.VerticalOffset + 40;
        var current = _currentPage;
        foreach (var (page, host) in _pageHosts.OrderBy(pair => pair.Key))
        {
            try
            {
                var top = host.TransformToVisual(PageHost).TransformPoint(new Point(0, 0)).Y;
                if (top <= offset)
                {
                    current = page;
                }
            }
            catch (Exception)
            {
                return;
            }
        }

        _currentPage = current;
        PageStateText.Text = _document is not null
            ? $"当前：第 {current} 页 · 共 {_document.PageCount} 页"
            : $"当前：第 {current} 页";
    }
}
