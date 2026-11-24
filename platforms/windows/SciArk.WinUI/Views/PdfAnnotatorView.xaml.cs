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
/// M3.3 annotated PDF reader. Pages are rasterized with <see cref="PdfDocument"/> and each page gets a
/// transparent <see cref="Canvas"/> on top that stores normalized geometry (0..1 of the page box), so
/// stored annotations survive zoom, window size and scroll offset. Every write goes through
/// <c>papers.saveAnnotation</c>/<c>papers.deleteAnnotation</c>; a failed save rolls the temporary
/// stroke back instead of leaving a mark that only looks saved.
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

    private readonly Dictionary<int, Canvas> _canvases = [];
    private readonly Dictionary<int, FrameworkElement> _pageHosts = [];
    private readonly List<PaperAnnotation> _annotations = [];
    private readonly Stack<string> _addedIds = new();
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

    // Live drag state for the page canvas that currently owns the pointer.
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
    }

    public enum AnnotatorTool
    {
        None,
        Select,
        Highlight,
        Ink,
        Note
    }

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
        _addedIds.Clear();
        _annotationsUnavailable = false;
        _currentPage = 1;
        HideNotice();
        ShowReaderState("正在打开 PDF…");
        ToolStateText.Text = "正在载入页面…";
        UpdateAnnotationSummary();
        Groups.Clear();

        await RenderPagesAsync(pdfPath);
        await LoadAnnotationsAsync();
    }

    /// <summary>Drops the rendered document when the hosting page closes the reader.</summary>
    public void Unload()
    {
        ClearDragState();
        PageHost.Children.Clear();
        _canvases.Clear();
        _pageHosts.Clear();
        _document = null;
        _annotations.Clear();
        _addedIds.Clear();
        Groups.Clear();
        _projectId = null;
        _paperId = null;
        PaperTitle = string.Empty;
        _annotationsUnavailable = false;
        HideNotice();
        ShowReaderState("正在打开 PDF…");
        UpdateAnnotationSummary();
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
            ReplaceAnnotations([]);
            ShowNotice(DescribeError(ex, "读取标注"));
            SetDrawingEnabled(false);
        }

        RefreshGroups();
        RenderAllAnnotations();
        UpdateAnnotationSummary();
    }

    private void ReplaceAnnotations(IEnumerable<PaperAnnotation> annotations)
    {
        _annotations.Clear();
        _annotations.AddRange(annotations
            .Where(annotation => annotation is not null)
            .OrderBy(annotation => annotation.Page)
            .ThenBy(annotation => annotation.CreatedAt, StringComparer.Ordinal));
    }

    private async Task SaveAnnotationAsync(PaperAnnotation annotation, Canvas canvas, FrameworkElement? visual)
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null || _saving)
        {
            return;
        }

        _saving = true;
        ShowListState($"正在保存第 {annotation.Page} 页的标注…");
        try
        {
            var result = await Task.Run(() => App.Core.SaveAnnotation(projectId, paperId, annotation));
            ReplaceAnnotations(result.Annotations);
            var stored = result.Annotation;
            if (stored is not null && !string.IsNullOrWhiteSpace(stored.Id))
            {
                _addedIds.Push(stored.Id);
            }

            _annotationsUnavailable = false;
            HideNotice();
            ShowListState($"已保存{AnnotationListItem.KindText(stored?.Kind ?? annotation.Kind)}（第 {annotation.Page} 页）。");
            RefreshGroups();
            RenderAllAnnotations();
            UpdateAnnotationSummary();
            AnnotationsChanged?.Invoke(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            // Roll back the temporary stroke: nothing stays on the page that the core does not know
            // about, otherwise the reader would look like it had saved.
            if (visual is not null)
            {
                canvas.Children.Remove(visual);
            }

            ShowListState(DescribeError(ex, "保存标注"));
            RenderAllAnnotations();
        }
        finally
        {
            _saving = false;
        }
    }

    private async Task DeleteAnnotationAsync(string id, string successMessage)
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null || string.IsNullOrWhiteSpace(id))
        {
            return;
        }

        try
        {
            var result = await Task.Run(() => App.Core.DeleteAnnotation(projectId, paperId, id));
            ReplaceAnnotations(result.Annotations);
            RemoveFromUndoStack(id);
            RefreshGroups();
            RenderAllAnnotations();
            UpdateAnnotationSummary();
            ShowListState(result.Deleted ? successMessage : "这条标注已经不在核心存储里，列表已刷新。");
            AnnotationsChanged?.Invoke(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            ShowListState(DescribeError(ex, "删除标注"));
        }
    }

    private async Task ExportAsync()
    {
        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null)
        {
            return;
        }

        ExportButton.IsEnabled = false;
        ShowListState("正在把标注压平进 PDF 副本…");
        try
        {
            var result = await Task.Run(() => App.Core.GetAnnotatedPdf(projectId, paperId));
            if (string.IsNullOrWhiteSpace(result.Path) || !File.Exists(result.Path))
            {
                ShowListState("核心返回的标注 PDF 路径不存在，已取消打开资源管理器。");
                return;
            }

            Process.Start(new ProcessStartInfo("explorer.exe", $"/select,\"{result.Path}\"")
            {
                UseShellExecute = true
            });
            ShowListState($"已导出标注 PDF：{result.Pages} 页、{result.Annotations} 条标注，已在资源管理器中定位。");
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

    private string DescribeError(Exception exception, string action) => exception switch
    {
        NativeCoreUnavailableException => "找不到原生核心 sciark_core.dll，标注功能不可用。",
        NativeCoreException core when IsUnavailable(core) =>
            $"当前核心还没有 M3.3 标注契约（{core.Code}），{action}需要 core 0.10.0；页面仍可正常阅读。",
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
    // Pointer / drawing
    // ---------------------------------------------------------------------------------------

    private void OnCanvasPointerPressed(int page, Canvas canvas, PointerRoutedEventArgs e)
    {
        if (_tool == AnnotatorTool.None)
        {
            return;
        }

        // Hitting an existing annotation deletes it; this works in every armed tool so the reader
        // never needs a separate "delete mode" round trip.
        if (e.OriginalSource is FrameworkElement { Tag: string existingId }
            && !string.IsNullOrWhiteSpace(existingId))
        {
            e.Handled = true;
            _ = DeleteAnnotationAsync(existingId, "已删除这条标注。");
            return;
        }

        if (_tool == AnnotatorTool.Select || _saving)
        {
            return;
        }

        var point = e.GetCurrentPoint(canvas).Position;
        if (_tool == AnnotatorTool.Note)
        {
            e.Handled = true;
            _ = AddNoteAsync(page, canvas, point);
            return;
        }

        if (!canvas.CapturePointer(e.Pointer))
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

    private void OnCanvasPointerReleased(Canvas canvas, PointerRoutedEventArgs e)
    {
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
            _ = SaveAnnotationAsync(new PaperAnnotation
            {
                Page = page,
                Kind = "highlight",
                Color = _color,
                Opacity = HighlightOpacity,
                Rect = rect,
                Quads = [rect]
            }, canvas, visual);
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
            _ = SaveAnnotationAsync(new PaperAnnotation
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
        }

        e.Handled = true;
    }

    private void CancelDrag(Canvas canvas)
    {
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
        await SaveAnnotationAsync(new PaperAnnotation
        {
            Page = page,
            Kind = "note",
            Color = _color,
            Opacity = 1,
            Rect = rect,
            Note = input.Text.Trim()
        }, canvas, null);
    }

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
            if (_canvases.TryGetValue(annotation.Page, out var canvas))
            {
                AddAnnotationVisual(canvas, annotation);
            }
        }
    }

    private void AddAnnotationVisual(Canvas canvas, PaperAnnotation annotation)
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
        ToolTipService.SetToolTip(visual, $"{summary.KindLabel} · {summary.Summary}\n点击可删除");
        canvas.Children.Add(visual);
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
    }

    private void UpdateAnnotationSummary()
    {
        AnnotationCountText.Text = $"{_annotations.Count} 条";
        UndoButton.IsEnabled = _addedIds.Count > 0 && !_annotationsUnavailable;
        ClearPageButton.IsEnabled = _annotations.Count > 0 && !_annotationsUnavailable;
    }

    private void RemoveFromUndoStack(string id)
    {
        if (_addedIds.Count == 0)
        {
            return;
        }

        var remaining = _addedIds.Reverse().Where(kept => kept != id).Reverse().ToArray();
        _addedIds.Clear();
        foreach (var kept in remaining)
        {
            _addedIds.Push(kept);
        }
    }

    private void ShowListState(string message)
    {
        ListStateText.Text = message;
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
        ColorBox.IsEnabled = enabled;
        UndoButton.IsEnabled = enabled && _addedIds.Count > 0;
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
        ApplyToolHitTesting();
        UpdateToolButtons();
        ToolStateText.Text = tool switch
        {
            AnnotatorTool.Select => "选择 / 删除：点击页面上的标注即可删除，这一模式不会新增笔迹。",
            AnnotatorTool.Highlight => "荧光笔：在页面上按住拖动，松开后立即保存到 NativeCore。",
            AnnotatorTool.Ink => "墨迹：按住拖动绘制一笔，松开后保存；保存失败会回滚这一笔。",
            AnnotatorTool.Note => "备注：在页面上点一下，输入文字后保存为一条备注标注。",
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
            _ => AnnotatorTool.None
        });
    }

    private void OnColorChanged(object sender, SelectionChangedEventArgs e)
    {
        if (ColorBox.SelectedItem is ComboBoxItem { Tag: string hex })
        {
            _color = hex;
        }
    }

    private async void OnUndoClick(object sender, RoutedEventArgs e)
    {
        if (_addedIds.Count == 0)
        {
            ShowListState("没有可撤销的笔迹：本次会话还没有成功保存的标注。");
            return;
        }

        var id = _addedIds.Peek();
        await DeleteAnnotationAsync(id, "已撤销上一笔标注。");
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

        var projectId = _projectId;
        var paperId = _paperId;
        if (projectId is null || paperId is null)
        {
            return;
        }

        ShowListState($"正在清空第 {page} 页的 {targets.Count} 条标注…");
        try
        {
            foreach (var target in targets)
            {
                if (!string.IsNullOrWhiteSpace(target.Id))
                {
                    await Task.Run(() => App.Core.DeleteAnnotation(projectId, paperId, target.Id));
                    RemoveFromUndoStack(target.Id);
                }
            }

            await LoadAnnotationsAsync();
            ShowListState($"第 {page} 页的 {targets.Count} 条标注已删除。");
            AnnotationsChanged?.Invoke(this, EventArgs.Empty);
        }
        catch (Exception ex)
        {
            ShowListState(DescribeError(ex, "清空本页"));
            await LoadAnnotationsAsync();
        }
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

    private void OnDeleteAnnotationClick(object sender, RoutedEventArgs e)
    {
        if (sender is FrameworkElement { Tag: string id })
        {
            _ = DeleteAnnotationAsync(id, "已删除这条标注。");
        }
    }

    private async void OnRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadAnnotationsAsync();
        ShowListState("标注列表已刷新。");
    }

    private async void OnExportClick(object sender, RoutedEventArgs e)
    {
        await ExportAsync();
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
