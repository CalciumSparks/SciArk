using System.Globalization;
using Microsoft.UI.Xaml;
using Microsoft.UI.Xaml.Controls;
using Microsoft.UI.Xaml.Media;
using SciArk.NativeCore;
using SciArk.WinUI.Models;
using Windows.Storage.Pickers;

namespace SciArk.WinUI.Views;

/// <summary>
/// Phase 2 (core 0.25.0) Read workspace: material import &amp; snapshots &amp; diff, notes /
/// screenshots / archives, glossary, explain history, and the evidence summary / revalidateAll /
/// diff helpers. Every flow degrades gracefully on older cores via
/// <see cref="NativeCoreClient.IsOlderCore"/>.
/// </summary>
public sealed partial class ResearchDeskPage
{
    private const string ArchiveOlderHint = "当前核心版本不支持资料库材料功能（需要 0.25.0）。";
    private const string MaterialsOlderHint = "当前核心版本不支持材料导入（需要 0.25.0）。";

    private List<MaterialSummary> _readMaterials = [];
    private List<NoteDto> _readNotes = [];
    private NoteFoldersResult _readNoteFolders = new();
    private List<GlossaryTerm> _readGlossaryTerms = [];
    private List<ExplainEntry> _readExplainHistory = [];
    private EvidenceSummary? _evidenceSummary;
    private string? _readExplainHighlightPassageId;
    private bool _suppressNoteFilter;
    private bool _materialsOlderCore;

    // -------------------------------------------------------------------------------------
    // Labels / formatting helpers
    // -------------------------------------------------------------------------------------

    private static string MaterialKindLabel(string? kind) => kind switch
    {
        "pdf" => "PDF",
        "docx" => "DOCX",
        "md" => "Markdown",
        "txt" => "文本",
        "bibtex" => "BibTeX",
        "ris" => "RIS",
        _ => string.IsNullOrWhiteSpace(kind) ? "材料" : kind
    };

    private static string MaterialStatusLabel(string? status) => status switch
    {
        "parsed" => "已解析",
        "needs_manual" => "需人工",
        "failed" => "失败",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status
    };

    private static string NoteKindLabel(string? kind) => kind switch
    {
        "note" => "笔记",
        "screenshot" => "截图",
        "archive" => "归档",
        _ => string.IsNullOrWhiteSpace(kind) ? "笔记" : kind
    };

    private static string ExplainKindLabel(string? kind) => kind switch
    {
        "term" => "术语",
        "formula" => "公式",
        "figure" => "图表引用",
        "table" => "表格",
        _ => "原句"
    };

    private static string EvidenceReasonLabel(string? reason) => reason switch
    {
        "exact_match" => "与原文一致",
        "passage_changed" => "来源段落已变化",
        "passage_missing" => "来源段落不存在",
        "quote_mismatch" => "摘录与段落不一致",
        _ => string.IsNullOrWhiteSpace(reason) ? "未知原因" : reason
    };

    private static string EvidenceStatusLabel(string? status) => status switch
    {
        "active" => "有效",
        "stale" => "待复核",
        _ => string.IsNullOrWhiteSpace(status) ? "未知" : status
    };

    private static string FormatBytes(long bytes)
    {
        if (bytes < 1024) return $"{bytes} B";
        if (bytes < 1024 * 1024) return $"{bytes / 1024.0:0.0} KB";
        return $"{bytes / (1024.0 * 1024.0):0.0} MB";
    }

    private static string FormatLocalTime(string? iso)
    {
        if (string.IsNullOrWhiteSpace(iso)) return "—";
        return DateTimeOffset.TryParse(iso, CultureInfo.InvariantCulture, DateTimeStyles.None, out var parsed)
            ? parsed.ToLocalTime().ToString("yyyy-MM-dd HH:mm", CultureInfo.InvariantCulture)
            : iso;
    }

    private static string ShortHash(string? hash, int length = 12) =>
        string.IsNullOrWhiteSpace(hash) ? "—" : hash.Length <= length ? hash : hash[..length];

    private static List<string> ParseTags(string? raw) =>
        (raw ?? string.Empty)
            .Split([',', '，', ';', '；', '\n'], StringSplitOptions.RemoveEmptyEntries | StringSplitOptions.TrimEntries)
            .Distinct(StringComparer.OrdinalIgnoreCase)
            .ToList();

    private static Border ChipView(string text, string backgroundKey = "SurfaceRaisedBrush", string foregroundKey = "InkSoftBrush")
    {
        return new Border
        {
            Background = Br(backgroundKey),
            BorderBrush = Br("LineSoftBrush"),
            BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(10),
            Padding = new Thickness(8, 2, 8, 2),
            VerticalAlignment = VerticalAlignment.Center,
            Child = new TextBlock
            {
                Text = text,
                FontSize = 10.5,
                FontWeight = Microsoft.UI.Text.FontWeights.SemiBold,
                Foreground = Br(foregroundKey),
            }
        };
    }

    // -------------------------------------------------------------------------------------
    // Material import toolbar
    // -------------------------------------------------------------------------------------

    private async void OnReadImportMaterialClick(object sender, RoutedEventArgs e)
    {
        if (App.MainWindow is null)
        {
            SetMaterialStatus("窗口尚未就绪，无法打开文件选择器。", error: true);
            return;
        }

        string? path;
        try
        {
            var picker = new FileOpenPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            foreach (var extension in new[] { ".pdf", ".docx", ".md", ".markdown", ".txt", ".bib", ".bibtex", ".ris" })
            {
                picker.FileTypeFilter.Add(extension);
            }
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);
            var file = await picker.PickSingleFileAsync();
            path = file?.Path;
        }
        catch (Exception ex)
        {
            SetMaterialStatus("打开文件选择器失败：" + ErrorMessage(ex), error: true);
            return;
        }

        if (string.IsNullOrWhiteSpace(path))
        {
            return;
        }

        var format = FormatFromExtension(Path.GetExtension(path));
        if (format is null)
        {
            SetMaterialStatus("不支持的文件类型；请选择 PDF、DOCX、Markdown、TXT、BibTeX 或 RIS。", error: true);
            return;
        }

        await ImportMaterialCoreAsync(new MaterialImportRequest
        {
            ProjectId = _projectId,
            Format = format,
            SourcePath = path,
            FileName = Path.GetFileName(path),
        });
    }

    private static string? FormatFromExtension(string? extension) => (extension ?? string.Empty).ToLowerInvariant() switch
    {
        ".pdf" => "pdf",
        ".docx" => "docx",
        ".md" or ".markdown" => "md",
        ".txt" => "txt",
        ".bib" or ".bibtex" => "bibtex",
        ".ris" => "ris",
        _ => null
    };

    private async void OnReadImportTextClick(object sender, RoutedEventArgs e)
    {
        var formatBox = new ComboBox
        {
            Style = St("FieldComboBoxStyle"),
            Width = 160,
            SelectedIndex = 0,
            HorizontalAlignment = HorizontalAlignment.Left
        };
        formatBox.Items.Add(new ComboBoxItem { Content = "Markdown（.md）", Tag = "md" });
        formatBox.Items.Add(new ComboBoxItem { Content = "纯文本（.txt）", Tag = "txt" });
        var titleBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            PlaceholderText = "材料标题（可选，留空由核心按内容推断）",
            MaxLength = 300
        };
        var textBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 180,
            MaxHeight = 260,
            PlaceholderText = "粘贴论文正文、读书笔记或整理好的资料文本…"
        };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "粘贴文本导入",
            Content = new ScrollViewer
            {
                MaxHeight = 520,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        captionBlock("格式"),
                        formatBox,
                        captionBlock("标题（可选）"),
                        titleBox,
                        captionBlock("正文文本"),
                        textBox,
                        Caption("扫描版 PDF 与 OCR 暂不支持；导入后会按段落切分并建立可检索来源。")
                    }
                }
            },
            PrimaryButtonText = "导入材料",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;

        var text = textBox.Text ?? string.Empty;
        if (string.IsNullOrWhiteSpace(text))
        {
            SetMaterialStatus("请粘贴要导入的文本内容。", error: true);
            return;
        }
        var format = (formatBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "md";
        await ImportMaterialCoreAsync(new MaterialImportRequest
        {
            ProjectId = _projectId,
            Format = format,
            Text = text,
            Title = string.IsNullOrWhiteSpace(titleBox.Text) ? null : titleBox.Text.Trim(),
        });
    }

    private void SetMaterialStatus(string message, bool error = false)
    {
        if (ReadMaterialStatusText is null) return;
        ReadMaterialStatusText.Text = message;
        ReadMaterialStatusText.Foreground = Br(error ? "EmberBrush" : "InkSoftBrush");
    }

    private async Task ImportMaterialCoreAsync(MaterialImportRequest request)
    {
        SetMaterialStatus("正在导入材料并切分段落…");
        try
        {
            var result = await CoreAsync(() => App.Core.ImportMaterial(request));
            var material = result.Material;
            var title = string.IsNullOrWhiteSpace(material.FileName) ? (material.Kind + " 材料") : material.FileName;
            var failed = material.Status is "failed" or "needs_manual";
            var message = $"已导入材料「{title}」· {MaterialKindLabel(material.Kind)} · {MaterialStatusLabel(material.Status)}" +
                $" · 段落 {result.PassageCount} · 页 {material.PageCount}";
            if (failed && (!string.IsNullOrWhiteSpace(material.ErrorCode) || !string.IsNullOrWhiteSpace(material.ErrorMessage)))
            {
                message += $" · {material.ErrorCode} {material.ErrorMessage}".TrimEnd();
            }
            if (material.Kind is "bibtex" or "ris")
            {
                message += $" · 收入 {result.Imported ?? 0} 篇 · 重复 {result.Duplicates ?? 0} 篇";
            }
            SetMaterialStatus(message, error: failed);

            await LoadReadMaterialsAsync();
            await LoadPapersAsync();
            await LoadEvidenceAsync();
            await RefreshMetricsAndRevisionsAsync();
            if (!string.IsNullOrWhiteSpace(ReadQueryBox.Text) && (_readHits.Count > 0 || !string.IsNullOrWhiteSpace(request.Text)))
            {
                await RunReadSearchAsync(ReadQueryBox.Text.Trim());
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _materialsOlderCore = true;
            SetMaterialStatus(MaterialsOlderHint, error: true);
            RenderReadMaterials();
        }
        catch (Exception ex)
        {
            SetMaterialStatus("导入失败：" + ErrorMessage(ex), error: true);
        }
    }

    // -------------------------------------------------------------------------------------
    // Materials list + preview + snapshot + diff
    // -------------------------------------------------------------------------------------

    private string? ReadMaterialFilter()
    {
        var tag = (ReadMaterialFilterBox?.SelectedItem as ComboBoxItem)?.Tag as string;
        return tag is null or "all" ? null : tag;
    }

    private async void OnReadMaterialsRefreshClick(object sender, RoutedEventArgs e)
    {
        await LoadReadMaterialsAsync();
    }

    private async void OnReadMaterialFilterChanged(object sender, SelectionChangedEventArgs e)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        await LoadReadMaterialsAsync();
    }

    private async Task LoadReadMaterialsAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        try
        {
            var kind = ReadMaterialFilter();
            var materials = await CoreAsync(() => App.Core.ListMaterials(_projectId, kind, null, 200));
            _readMaterials = materials;
            _materialsOlderCore = false;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _readMaterials = [];
            _materialsOlderCore = true;
        }
        catch (Exception ex)
        {
            SetMaterialStatus("读取材料列表失败：" + ErrorMessage(ex), error: true);
        }
        RenderReadMaterials();
    }

    private void RenderReadMaterials()
    {
        if (ReadMaterialsPanel is null) return;
        ReadMaterialsPanel.Children.Clear();
        if (ReadMaterialsCountText is not null)
            ReadMaterialsCountText.Text = $"共 {_readMaterials.Count} 份";
        if (_materialsOlderCore)
        {
            ReadMaterialsPanel.Children.Add(Caption(ArchiveOlderHint));
            return;
        }
        if (_readMaterials.Count == 0)
        {
            ReadMaterialsPanel.Children.Add(Caption("资料库还没有材料。点「导入材料…」选择本地 PDF/DOCX/Markdown/TXT/BibTeX/RIS，或粘贴文本导入。"));
            return;
        }

        foreach (var material in _readMaterials)
        {
            var copy = material; // snapshot for closures
            var body = new StackPanel { Spacing = 5 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            var title = string.IsNullOrWhiteSpace(copy.FileName) ? $"{MaterialKindLabel(copy.Kind)} 材料" : copy.FileName;
            header.Children.Add(Txt(title, "FormLabelTextStyle", wrap: false, selectable: true));
            header.Children.Add(ChipView(MaterialKindLabel(copy.Kind), "PrimarySoftBrush", "PrimaryDeepBrush"));
            var statusBrush = copy.Status switch
            {
                "parsed" => ("MossSoftBrush", "MossDeepBrush"),
                "failed" => ("EmberSoftBrush", "EmberDeepBrush"),
                _ => ("GoldSoftBrush", "GoldDeepBrush")
            };
            header.Children.Add(ChipView(MaterialStatusLabel(copy.Status), statusBrush.Item1, statusBrush.Item2));
            body.Children.Add(header);

            var meta = $"{copy.CharCount:N0} 字 · {copy.PageCount} 页 · {FormatBytes(copy.Bytes)} · sha256 {ShortHash(copy.Sha256)} · {FormatLocalTime(copy.IngestedAt)}";
            body.Children.Add(Caption(meta));
            if (!string.IsNullOrWhiteSpace(copy.ErrorMessage) || !string.IsNullOrWhiteSpace(copy.ErrorCode))
            {
                var error = string.IsNullOrWhiteSpace(copy.ErrorMessage) ? copy.ErrorCode : $"{copy.ErrorCode} · {copy.ErrorMessage}".TrimStart(' ', '·');
                body.Children.Add(Caption(error, "EmberBrush"));
            }
            if (!string.IsNullOrWhiteSpace(copy.PaperId))
            {
                body.Children.Add(Caption($"关联文献：{PaperTitle(copy.PaperId)}（{ShortHash(copy.PaperId, 8)}）"));
            }

            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("读取/预览原文", "SecondaryButtonStyle", async (_, _) => await PreviewMaterialAsync(copy)));
            actions.Children.Add(ActionButton("拍快照", "SecondaryButtonStyle", async (_, _) => await SnapshotMaterialAsync(copy)));
            actions.Children.Add(ActionButton("快照与差异", "GhostButtonStyle", async (_, _) => await OpenMaterialDiffDialogAsync(copy)));
            actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) => await DeleteMaterialAsync(copy)));
            body.Children.Add(actions);
            ReadMaterialsPanel.Children.Add(Card(body));
        }
    }

    private async Task PreviewMaterialAsync(MaterialSummary material)
    {
        try
        {
            SetMaterialStatus("正在读取材料原文…");
            var read = await CoreAsync(() => App.Core.ReadMaterial(_projectId, material.Id));
            var full = read.Text ?? string.Empty;
            const int previewLimit = 20000;
            var truncated = full.Length > previewLimit;
            var preview = truncated ? full[..previewLimit] + $"\n\n…（已截断，仅预览前 {previewLimit:N0} 字符；全文 {full.Length:N0} 字符）" : full;
            var body = new StackPanel { Spacing = 8 };
            body.Children.Add(Caption($"{read.Material.FileName} · {MaterialKindLabel(read.Material.Kind)} · {MaterialStatusLabel(read.Material.Status)} · {full.Length:N0} 字 · {read.Material.PageCount} 页"));
            body.Children.Add(new ScrollViewer
            {
                MaxHeight = 460,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = Txt(string.IsNullOrEmpty(preview) ? "（没有可显示的文本；请查看状态与错误信息）" : preview, "BodyTextStyle", selectable: true)
            });
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "材料原文预览",
                Content = body,
                PrimaryButtonText = "复制原文",
                CloseButtonText = "关闭",
                DefaultButton = ContentDialogButton.Close
            };
            var result = await dialog.ShowAsync();
            if (result == ContentDialogResult.Primary)
            {
                CopyTextToClipboard(full);
                SetMaterialStatus($"已复制「{read.Material.FileName}」原文（{full.Length:N0} 字符）。");
            }
            else
            {
                SetMaterialStatus(string.Empty);
            }
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _materialsOlderCore = true;
            SetMaterialStatus(MaterialsOlderHint, error: true);
        }
        catch (Exception ex)
        {
            SetMaterialStatus("读取材料失败：" + ErrorMessage(ex), error: true);
        }
    }

    private async Task SnapshotMaterialAsync(MaterialSummary material)
    {
        try
        {
            SetMaterialStatus("正在拍快照…");
            var snapshot = await CoreAsync(() => App.Core.SnapshotMaterial(_projectId, material.Id));
            SetMaterialStatus($"已拍快照 · 段落 {snapshot.PassageCount} · {FormatLocalTime(snapshot.CapturedAt)} · sha256 {ShortHash(snapshot.Sha256)}");
            await LoadReadMaterialsAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetMaterialStatus("当前核心版本不支持材料快照（需要 0.25.0）。", error: true);
        }
        catch (Exception ex)
        {
            SetMaterialStatus("拍快照失败：" + ErrorMessage(ex), error: true);
        }
    }

    private async Task DeleteMaterialAsync(MaterialSummary material)
    {
        var title = string.IsNullOrWhiteSpace(material.FileName) ? $"{MaterialKindLabel(material.Kind)} 材料" : material.FileName;
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "删除材料？",
            Content = Txt($"将删除材料「{title}」及其快照记录；已生成的证据卡与文献不会被删除。此操作不可撤销。", "BodyTextStyle"),
            PrimaryButtonText = "删除",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteMaterial(_projectId, material.Id));
            SetMaterialStatus($"已删除材料「{title}」。");
            await LoadReadMaterialsAsync();
            await LoadEvidenceAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetMaterialStatus("当前核心版本不支持删除材料（需要 0.25.0）。", error: true);
        }
        catch (Exception ex)
        {
            SetMaterialStatus("删除材料失败：" + ErrorMessage(ex), error: true);
        }
    }

    private async Task OpenMaterialDiffDialogAsync(MaterialSummary material)
    {
        List<SnapshotMeta> snapshots;
        try
        {
            SetMaterialStatus("正在读取快照…");
            snapshots = await CoreAsync(() => App.Core.ListMaterialSnapshots(_projectId, material.Id, 100));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            SetMaterialStatus("当前核心版本不支持材料快照差异（需要 0.25.0）。", error: true);
            return;
        }
        catch (Exception ex)
        {
            SetMaterialStatus("读取快照失败：" + ErrorMessage(ex), error: true);
            return;
        }

        if (snapshots.Count == 0)
        {
            SetMaterialStatus("这份材料还没有快照。先点「拍快照」，再回来查看差异。");
            return;
        }

        var fromBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        fromBox.Items.Add(new ComboBoxItem { Content = "自动（上一快照）", Tag = string.Empty });
        var toBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        toBox.Items.Add(new ComboBoxItem { Content = "最新快照（自动）", Tag = string.Empty });
        foreach (var snapshot in snapshots)
        {
            var label = $"{FormatLocalTime(snapshot.CapturedAt)} · {snapshot.PassageCount} 段 · {ShortHash(snapshot.ContentHash, 10)}";
            fromBox.Items.Add(new ComboBoxItem { Content = label, Tag = snapshot.Id });
            toBox.Items.Add(new ComboBoxItem { Content = label, Tag = snapshot.Id });
        }
        fromBox.SelectedIndex = snapshots.Count >= 2 ? snapshots.Count : 0; // oldest snapshot when available
        toBox.SelectedIndex = 0;

        var diffPanel = new StackPanel { Spacing = 6 };
        MaterialDiff? currentDiff = null;
        var diffTitle = Txt("差异", "SectionTitleTextStyle");

        async Task RecomputeAsync()
        {
            var fromId = (fromBox.SelectedItem as ComboBoxItem)?.Tag as string;
            var toId = (toBox.SelectedItem as ComboBoxItem)?.Tag as string;
            diffPanel.Children.Clear();
            diffPanel.Children.Add(Caption("正在计算差异…"));
            try
            {
                currentDiff = await CoreAsync(() => App.Core.DiffMaterial(
                    _projectId,
                    material.Id,
                    string.IsNullOrWhiteSpace(fromId) ? null : fromId,
                    string.IsNullOrWhiteSpace(toId) ? null : toId));
                RenderMaterialDiff(diffPanel, currentDiff);
            }
            catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
            {
                diffPanel.Children.Clear();
                diffPanel.Children.Add(Caption("当前核心版本不支持材料差异（需要 0.25.0）。", "EmberBrush"));
            }
            catch (Exception ex)
            {
                diffPanel.Children.Clear();
                diffPanel.Children.Add(Caption("计算差异失败：" + ErrorMessage(ex), "EmberBrush"));
            }
        }

        var content = new StackPanel { Spacing = 8 };
        content.Children.Add(Txt(material.FileName, "FormLabelTextStyle", selectable: true));
        content.Children.Add(Caption("从快照（起点）"));
        content.Children.Add(fromBox);
        content.Children.Add(Caption("到快照（终点）"));
        content.Children.Add(toBox);
        var recomputeButton = new Button { Content = "重新计算差异", Style = St("SecondaryButtonStyle"), HorizontalAlignment = HorizontalAlignment.Left };
        recomputeButton.Click += async (_, _) => await RecomputeAsync();
        content.Children.Add(recomputeButton);
        content.Children.Add(diffTitle);
        content.Children.Add(new ScrollViewer
        {
            MaxHeight = 340,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = diffPanel
        });

        await RecomputeAsync();
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = $"快照与差异 · {material.FileName}",
            Content = content,
            PrimaryButtonText = "复制差异摘要",
            CloseButtonText = "关闭",
            DefaultButton = ContentDialogButton.Close
        };
        if (await dialog.ShowAsync() == ContentDialogResult.Primary)
        {
            if (currentDiff is not null)
            {
                CopyTextToClipboard(BuildMaterialDiffText(material, currentDiff));
                SetMaterialStatus($"已复制「{material.FileName}」的差异摘要。");
            }
            else
            {
                SetMaterialStatus("还没有可复制的差异结果。", error: true);
            }
        }
        else
        {
            SetMaterialStatus(string.Empty);
        }
    }

    private static void RenderMaterialDiff(StackPanel target, MaterialDiff diff)
    {
        target.Children.Clear();
        target.Children.Add(Txt(diff.Summary, "BodyTextStyle"));
        var range = $"对比：{(diff.From is null ? "（无起点快照）" : FormatLocalTime(diff.From.CapturedAt) + " · " + diff.From.PassageCount + " 段")}" +
            $" → {FormatLocalTime(diff.To.CapturedAt)} · {diff.To.PassageCount} 段";
        target.Children.Add(Caption($"{range} · 未变 {diff.Unchanged} 段"));
        AppendDiffSection(target, "新增段落", diff.Added, "MossBrush");
        AppendDiffSection(target, "修改段落", diff.Modified, "GoldBrush");
        AppendDiffSection(target, "删除段落", diff.Removed, "EmberBrush");
    }

    private static void AppendDiffSection(StackPanel target, string title, List<MaterialDiffItem> items, string brushKey)
    {
        if (items.Count == 0)
        {
            target.Children.Add(Caption($"{title}：0 段"));
            return;
        }
        target.Children.Add(Txt($"{title}（{items.Count}）", "FormLabelTextStyle"));
        foreach (var item in items)
        {
            var body = new StackPanel { Spacing = 2 };
            body.Children.Add(Caption($"段落 {item.Ordinal + 1} · {ShortHash(item.TextHash ?? item.AfterHash ?? item.BeforeHash, 10)}", brushKey));
            body.Children.Add(Txt(Shorten(item.Snippet, 400), "CaptionTextStyle", selectable: true));
            target.Children.Add(Card(body));
        }
    }

    private static string BuildMaterialDiffText(MaterialSummary material, MaterialDiff diff)
    {
        var builder = new System.Text.StringBuilder();
        builder.AppendLine($"材料：{material.FileName}（{material.Kind} · sha256 {ShortHash(material.Sha256)}）");
        builder.AppendLine($"起点：{(diff.From is null ? "（无）" : $"{diff.From.CapturedAt} · {diff.From.PassageCount} 段")}");
        builder.AppendLine($"终点：{diff.To.CapturedAt} · {diff.To.PassageCount} 段");
        builder.AppendLine($"摘要：{diff.Summary}（未变 {diff.Unchanged} 段）");
        foreach (var (title, items) in new (string, List<MaterialDiffItem>)[] { ("新增", diff.Added), ("修改", diff.Modified), ("删除", diff.Removed) })
        {
            builder.AppendLine($"--- {title}（{items.Count}） ---");
            foreach (var item in items)
            {
                builder.AppendLine($"[{item.Ordinal + 1}] {item.Snippet}");
            }
        }
        return builder.ToString().TrimEnd();
    }

    // -------------------------------------------------------------------------------------
    // Evidence summary / revalidateAll / diff
    // -------------------------------------------------------------------------------------

    private async Task LoadEvidenceSummaryAsync()
    {
        try
        {
            _evidenceSummary = await CoreAsync(() => App.Core.EvidenceSummary(_projectId));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _evidenceSummary = null;
        }
        catch
        {
            _evidenceSummary = null;
        }
    }

    private string BuildEvidenceSummaryLine()
    {
        var summary = _evidenceSummary;
        if (summary is null)
        {
            var active = _evidence.Count(card => card.Status == "active");
            var stale = _evidence.Count - active;
            return $"共 {_evidence.Count} · 有效 {active} · 待复核 {stale}（按状态聚合需 0.25.0 核心，当前按卡片统计）";
        }

        var parts = new List<string>
        {
            $"共 {summary.Total} · 有效 {summary.Active} · 待复核 {summary.Stale}"
        };
        if (summary.ByStatus.Count > 0)
        {
            parts.Add("状态：" + string.Join(" / ", summary.ByStatus.Select(s => $"{EvidenceStatusLabel(s.Status)} {s.Count}")));
        }
        if (summary.BySourceType.Count > 0)
        {
            parts.Add("来源：" + string.Join(" / ", summary.BySourceType.Select(s => $"{(s.SourceType == "fulltext" ? "全文" : s.SourceType == "abstract" ? "摘要" : s.SourceType == "material" ? "材料" : s.SourceType)} {s.Count}")));
        }
        if (summary.ByPaper.Count > 0)
        {
            var papers = summary.ByPaper.Take(4).Select(p =>
            {
                var label = string.IsNullOrWhiteSpace(p.PaperTitle) ? PaperTitle(p.PaperId) : Shorten(p.PaperTitle, 28);
                return $"{label} {p.Total} 条（有效 {p.Active} / 待复核 {p.Stale}）";
            });
            parts.Add("按文献：" + string.Join("；", papers) + (summary.ByPaper.Count > 4 ? $"；等 {summary.ByPaper.Count} 篇" : string.Empty));
        }
        return string.Join(" · ", parts);
    }

    private async void OnReadEvidenceRevalidateAllClick(object sender, RoutedEventArgs e)
    {
        if (ReadEvidenceSummaryText is null) return;
        ReadEvidenceSummaryText.Text = "正在重新验证全部证据卡…";
        try
        {
            var result = await CoreAsync(() => App.Core.RevalidateAllEvidence(_projectId));
            await LoadEvidenceAsync();
            var changed = result.Items
                .Where(item => item.BeforeStatus != item.AfterStatus || item.AfterStatus == "stale")
                .Take(5)
                .Select(item => $"{Shorten(item.Id, 8)}：{EvidenceStatusLabel(item.BeforeStatus)}→{EvidenceStatusLabel(item.AfterStatus)}（{EvidenceReasonLabel(item.Reason)}）");
            var line = $"已重新验证 {result.Revalidated} 条 · 有效 {result.Active} · 待复核 {result.Stale}";
            var extra = changed.ToList();
            if (extra.Count > 0) line += "\n" + string.Join("；", extra);
            ReadEvidenceSummaryText.Text = line;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            ReadEvidenceSummaryText.Text = "当前核心版本不支持全部重新验证（需要 0.25.0）。";
        }
        catch (Exception ex)
        {
            ReadEvidenceSummaryText.Text = "全部重新验证失败：" + ErrorMessage(ex);
        }
    }

    private async Task OpenEvidenceDiffDialogAsync(DeskEvidenceCard card)
    {
        try
        {
            var diff = await CoreAsync(() => App.Core.EvidenceDiff(_projectId, card.Id));
            var cardInfo = diff.Card;
            var explanation = diff.Explanation;
            var body = new StackPanel { Spacing = 6 };
            body.Children.Add(Caption($"摘录：{Shorten(string.IsNullOrWhiteSpace(cardInfo.Quote) ? card.Quote : cardInfo.Quote, 260)}"));
            body.Children.Add(Txt($"状态：{EvidenceStatusLabel(explanation.Status)} · 原因：{EvidenceReasonLabel(explanation.Reason)}", "FormLabelTextStyle"));
            body.Children.Add(Caption($"摘录仍在来源段落中：{(explanation.QuoteFound ? "是" : "否")} · 来源段落存在：{(explanation.PassageExists ? "是" : "否")}"));
            body.Children.Add(Caption($"原摘录哈希：{ShortHash(explanation.BeforeQuoteHash, 24)}"));
            body.Children.Add(Caption($"当前段落哈希：{ShortHash(explanation.CurrentPassageHash ?? string.Empty, 24)}"));
            if (!string.IsNullOrWhiteSpace(explanation.Message)) body.Children.Add(Txt(explanation.Message, "BodyTextStyle", selectable: true));
            if (!string.IsNullOrWhiteSpace(explanation.CurrentSnippet))
            {
                body.Children.Add(Caption("当前来源段落："));
                body.Children.Add(Txt(explanation.CurrentSnippet, "QuoteTextStyle", selectable: true));
            }
            var dialog = new ContentDialog
            {
                XamlRoot = XamlRoot,
                Title = "证据差异说明",
                Content = new ScrollViewer
                {
                    MaxHeight = 460,
                    VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                    Content = body
                },
                CloseButtonText = "关闭",
                DefaultButton = ContentDialogButton.Close
            };
            await dialog.ShowAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (ReadEvidenceSummaryText is not null)
                ReadEvidenceSummaryText.Text = "当前核心版本不支持证据差异说明（需要 0.25.0）。";
        }
        catch (Exception ex)
        {
            SetError("差异说明失败：" + ErrorMessage(ex));
        }
    }

    private string NoteTitleFor(string noteId)
    {
        var note = _readNotes.FirstOrDefault(item => item.Id == noteId);
        return note is null ? "笔记 " + ShortHash(noteId, 8) : Shorten(string.IsNullOrWhiteSpace(note.Title) ? "无标题笔记" : note.Title, 30);
    }

    // -------------------------------------------------------------------------------------
    // Notes / screenshots / archives
    // -------------------------------------------------------------------------------------

    private async Task LoadReadArchiveAsync()
    {
        await LoadReadNotesAsync();
        await LoadReadGlossaryAsync(ReadGlossaryQueryBox?.Text?.Trim());
        await LoadReadExplainHistoryAsync();
    }

    private async void OnReadNotesRefreshClick(object sender, RoutedEventArgs e) => await LoadReadNotesAsync();

    private async void OnReadNotesSearchClick(object sender, RoutedEventArgs e) => await LoadReadNotesAsync();

    private async void OnReadNoteFilterChanged(object sender, SelectionChangedEventArgs e)
    {
        if (_suppressNoteFilter || string.IsNullOrEmpty(_projectId)) return;
        await LoadReadNotesAsync();
    }

    private async Task LoadReadNotesAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        var kindTag = (ReadNoteKindBox?.SelectedItem as ComboBoxItem)?.Tag as string;
        var kind = kindTag is null or "all" ? null : kindTag;
        var folderTag = (ReadNoteFolderBox?.SelectedItem as ComboBoxItem)?.Tag as string;
        var folder = string.IsNullOrWhiteSpace(folderTag) ? null : folderTag;
        var query = ReadNoteQueryBox?.Text?.Trim();
        try
        {
            var notesTask = CoreAsync(() => App.Core.ListNotes(_projectId, kind, folder, query: string.IsNullOrWhiteSpace(query) ? null : query, limit: 200));
            var foldersTask = CoreAsync(() => App.Core.ListNoteFolders(_projectId));
            await Task.WhenAll(notesTask, foldersTask);
            _readNotes = notesTask.Result;
            _readNoteFolders = foldersTask.Result;
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _readNotes = [];
            _readNoteFolders = new NoteFoldersResult();
            RenderReadNotes(olderCore: true);
            return;
        }
        catch (Exception ex)
        {
            SetError("读取资料库笔记失败：" + ErrorMessage(ex));
        }
        PopulateNoteFolderFilter();
        RenderReadNotes();
    }

    private void PopulateNoteFolderFilter()
    {
        if (ReadNoteFolderBox is null) return;
        var keep = (ReadNoteFolderBox.SelectedItem as ComboBoxItem)?.Tag as string ?? string.Empty;
        _suppressNoteFilter = true;
        try
        {
            ReadNoteFolderBox.Items.Clear();
            ReadNoteFolderBox.Items.Add(new ComboBoxItem { Content = "全部文件夹", Tag = string.Empty });
            foreach (var folder in _readNoteFolders.Folders)
            {
                var label = string.IsNullOrWhiteSpace(folder.Folder) ? "未分类" : folder.Folder;
                ReadNoteFolderBox.Items.Add(new ComboBoxItem { Content = $"{label}（{folder.Count}）", Tag = folder.Folder });
            }
            var index = 0;
            for (var i = 1; i < ReadNoteFolderBox.Items.Count; i++)
            {
                if (ReadNoteFolderBox.Items[i] is ComboBoxItem item && (item.Tag as string) == keep)
                {
                    index = i;
                    break;
                }
            }
            ReadNoteFolderBox.SelectedIndex = index;
        }
        finally
        {
            _suppressNoteFilter = false;
        }
    }

    private void RenderReadNotes(bool olderCore = false)
    {
        if (ReadNotesPanel is null) return;
        ReadNotesPanel.Children.Clear();
        if (ReadNotesCountText is not null)
            ReadNotesCountText.Text = $"共 {_readNotes.Count} 条";
        if (ReadNotesFoldersText is not null)
        {
            if (olderCore)
            {
                ReadNotesFoldersText.Text = "当前核心版本不支持资料库笔记（需要 0.25.0）。";
            }
            else if (_readNoteFolders.Folders.Count == 0)
            {
                ReadNotesFoldersText.Text = "还没有笔记文件夹。点「新建笔记」记录想法、截图或归档资料。";
            }
            else
            {
                var folders = _readNoteFolders.Folders.Select(f =>
                    $"{(string.IsNullOrWhiteSpace(f.Folder) ? "未分类" : f.Folder)} {f.Count}");
                ReadNotesFoldersText.Text = $"文件夹（共 {_readNoteFolders.Total} 条）：" + string.Join(" · ", folders);
            }
        }
        if (olderCore)
        {
            ReadNotesPanel.Children.Add(Caption(ArchiveOlderHint));
            return;
        }
        if (_readNotes.Count == 0)
        {
            ReadNotesPanel.Children.Add(Caption("没有匹配的笔记。可以切换类型/文件夹筛选，或点「新建笔记」。"));
            return;
        }

        foreach (var note in _readNotes)
        {
            var copy = note;
            var body = new StackPanel { Spacing = 5 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            header.Children.Add(ChipView(NoteKindLabel(copy.Kind), "SkySoftBrush", "SkyDeepBrush"));
            header.Children.Add(Txt(string.IsNullOrWhiteSpace(copy.Title) ? "无标题笔记" : copy.Title, "FormLabelTextStyle", wrap: false, selectable: true));
            if (!string.IsNullOrWhiteSpace(copy.Folder)) header.Children.Add(ChipView(copy.Folder));
            body.Children.Add(header);
            if (!string.IsNullOrWhiteSpace(copy.Body))
            {
                body.Children.Add(Txt(Shorten(copy.Body, 240), "BodyTextStyle", selectable: true));
            }
            if (copy.Tags.Count > 0) body.Children.Add(Caption("标签：" + string.Join(" / ", copy.Tags)));
            if (!string.IsNullOrWhiteSpace(copy.FileName))
            {
                body.Children.Add(Caption($"附件：{copy.FileName} · {FormatBytes(copy.Bytes)} · sha256 {ShortHash(copy.Sha256)}"));
            }
            body.Children.Add(Caption($"创建 {FormatLocalTime(copy.CreatedAt)} · 更新 {FormatLocalTime(copy.UpdatedAt)}"));

            if (copy.Links.Count > 0)
            {
                var linksPanel = new StackPanel { Spacing = 3 };
                foreach (var link in copy.Links)
                {
                    var linkRow = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
                    linkRow.Children.Add(Caption(DescribeNoteLink(link)));
                    var linkCopy = link;
                    linkRow.Children.Add(ActionButton("取消关联", "GhostButtonStyle", async (_, _) => await UnlinkNoteAsync(copy, linkCopy)));
                    linksPanel.Children.Add(linkRow);
                }
                body.Children.Add(linksPanel);
            }

            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("编辑", "SecondaryButtonStyle", async (_, _) => await EditNoteAsync(copy)));
            actions.Children.Add(ActionButton("关联证据/材料/文献", "SecondaryButtonStyle", async (_, _) => await OpenNoteLinkDialogAsync(copy)));
            actions.Children.Add(ActionButton("复制出处摘要", "GhostButtonStyle", (_, _) =>
            {
                CopyTextToClipboard(BuildNoteSourceSummary(copy));
                if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = $"已复制「{Shorten(copy.Title, 30)}」的出处摘要到剪贴板。";
            }));
            actions.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) => await DeleteNoteAsync(copy)));
            body.Children.Add(actions);
            ReadNotesPanel.Children.Add(Card(body));
        }
    }

    private string DescribeNoteLink(NoteLink link) => link.TargetType switch
    {
        "evidence" => $"证据：{EvidenceLabelFor(link.TargetId)}",
        "material" => $"材料：{MaterialLabelFor(link.TargetId)}",
        "paper" => $"文献：{PaperTitle(link.TargetId)}",
        _ => $"{link.TargetType}：{ShortHash(link.TargetId, 8)}"
    };

    private string EvidenceLabelFor(string id)
    {
        var card = _evidence.FirstOrDefault(item => item.Id == id);
        return card is null ? "证据卡 " + ShortHash(id, 8) : Shorten(card.Quote, 40);
    }

    private string MaterialLabelFor(string id)
    {
        var material = _readMaterials.FirstOrDefault(item => item.Id == id);
        return material is null ? "材料 " + ShortHash(id, 8) : string.IsNullOrWhiteSpace(material.FileName) ? MaterialKindLabel(material.Kind) : material.FileName;
    }

    private string BuildNoteSourceSummary(NoteDto note)
    {
        var builder = new System.Text.StringBuilder();
        builder.AppendLine($"笔记：{note.Title}（{NoteKindLabel(note.Kind)}）");
        builder.AppendLine($"文件夹：{(string.IsNullOrWhiteSpace(note.Folder) ? "未分类" : note.Folder)}");
        builder.AppendLine($"标签：{(note.Tags.Count == 0 ? "无" : string.Join(", ", note.Tags))}");
        builder.AppendLine($"关联：{(note.Links.Count == 0 ? "无" : string.Join("；", note.Links.Select(DescribeNoteLink)))}");
        if (!string.IsNullOrWhiteSpace(note.FileName))
        {
            builder.AppendLine($"附件：{note.FileName} · {note.Bytes} bytes · sha256 {note.Sha256}");
        }
        builder.AppendLine($"创建：{note.CreatedAt} · 更新：{note.UpdatedAt}");
        builder.AppendLine($"笔记 ID：{note.Id}");
        if (!string.IsNullOrWhiteSpace(note.Body)) builder.AppendLine().AppendLine(note.Body);
        return builder.ToString().TrimEnd();
    }

    private async void OnReadNoteCreateClick(object sender, RoutedEventArgs e) => await EditNoteAsync(null);

    private async Task EditNoteAsync(NoteDto? existing)
    {
        var kindBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Left, Width = 140 };
        kindBox.Items.Add(new ComboBoxItem { Content = "笔记", Tag = "note" });
        kindBox.Items.Add(new ComboBoxItem { Content = "截图", Tag = "screenshot" });
        kindBox.Items.Add(new ComboBoxItem { Content = "归档", Tag = "archive" });
        kindBox.SelectedIndex = existing?.Kind switch { "screenshot" => 1, "archive" => 2, _ => 0 };
        var titleBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 200, Text = existing?.Title ?? string.Empty, PlaceholderText = "标题（必填）" };
        var bodyBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 100,
            MaxLength = 20000,
            Text = existing?.Body ?? string.Empty,
            PlaceholderText = "笔记正文、摘录说明或归档备注…"
        };
        var folderBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 120, Text = existing?.Folder ?? string.Empty, PlaceholderText = "文件夹（可选，例如：方法 / 待读）" };
        var tagsBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 400, Text = existing is null ? string.Empty : string.Join(", ", existing.Tags), PlaceholderText = "标签，用逗号分隔" };

        string? attachPath = null;
        var attachLabel = new TextBlock
        {
            Style = St("CaptionTextStyle"),
            Text = existing is { FileName.Length: > 0 } ? $"已存附件：{existing.FileName}" : "未选择附件",
            VerticalAlignment = VerticalAlignment.Center,
            TextWrapping = TextWrapping.Wrap
        };
        var attachButton = new Button { Content = "选择附件…", Style = St("SecondaryButtonStyle") };
        attachButton.Click += async (_, _) =>
        {
            if (App.MainWindow is null) return;
            var picker = new FileOpenPicker
            {
                SuggestedStartLocation = PickerLocationId.DocumentsLibrary,
                ViewMode = PickerViewMode.List
            };
            picker.FileTypeFilter.Add("*");
            var hwnd = WinRT.Interop.WindowNative.GetWindowHandle(App.MainWindow);
            WinRT.Interop.InitializeWithWindow.Initialize(picker, hwnd);
            var file = await picker.PickSingleFileAsync();
            if (file is null || string.IsNullOrWhiteSpace(file.Path)) return;
            attachPath = file.Path;
            attachLabel.Text = $"待上传附件：{file.Name}";
        };

        var panel = new StackPanel { Spacing = 8 };
        if (existing is null)
        {
            panel.Children.Add(captionBlock("类型"));
            panel.Children.Add(kindBox);
        }
        else
        {
            panel.Children.Add(Caption($"类型：{NoteKindLabel(existing.Kind)}（创建后不可更改）"));
        }
        panel.Children.Add(captionBlock("标题"));
        panel.Children.Add(titleBox);
        panel.Children.Add(captionBlock("正文"));
        panel.Children.Add(bodyBox);
        panel.Children.Add(captionBlock("文件夹"));
        panel.Children.Add(folderBox);
        panel.Children.Add(captionBlock("标签"));
        panel.Children.Add(tagsBox);
        if (existing is null)
        {
            panel.Children.Add(captionBlock("附件（可选）"));
            panel.Children.Add(Row(attachButton, attachLabel));
        }

        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = existing is null ? "新建笔记" : "编辑笔记",
            Content = new ScrollViewer
            {
                MaxHeight = 540,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = panel
            },
            PrimaryButtonText = existing is null ? "创建" : "保存",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;

        var title = titleBox.Text.Trim();
        if (title.Length == 0)
        {
            if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = "笔记标题不能为空。";
            return;
        }
        try
        {
            if (existing is null)
            {
                var kind = (kindBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "note";
                var request = new NoteCreateRequest
                {
                    ProjectId = _projectId,
                    Kind = kind,
                    Title = title,
                    Body = bodyBox.Text ?? string.Empty,
                    Folder = string.IsNullOrWhiteSpace(folderBox.Text) ? null : folderBox.Text.Trim(),
                    Tags = ParseTags(tagsBox.Text),
                };
                if (!string.IsNullOrWhiteSpace(attachPath))
                {
                    request.SourcePath = attachPath;
                    request.FileName = Path.GetFileName(attachPath);
                }
                await CoreAsync(() => App.Core.CreateNote(request));
            }
            else
            {
                await CoreAsync(() => App.Core.UpdateNote(new NoteUpdateRequest
                {
                    ProjectId = _projectId,
                    Id = existing.Id,
                    Title = title,
                    Body = bodyBox.Text ?? string.Empty,
                    Folder = folderBox.Text.Trim(),
                    Tags = ParseTags(tagsBox.Text),
                }));
            }
            await LoadReadNotesAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = ArchiveOlderHint;
        }
        catch (Exception ex)
        {
            SetError("保存笔记失败：" + ErrorMessage(ex));
        }
    }

    private async Task DeleteNoteAsync(NoteDto note)
    {
        var confirm = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "删除笔记？",
            Content = Txt($"将删除{NoteKindLabel(note.Kind)}「{note.Title}」；证据卡与文献不受影响。此操作不可撤销。", "BodyTextStyle"),
            PrimaryButtonText = "删除",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Close
        };
        if (await confirm.ShowAsync() != ContentDialogResult.Primary) return;
        try
        {
            await CoreAsync(() => App.Core.DeleteNote(_projectId, note.Id));
            await LoadReadNotesAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = ArchiveOlderHint;
        }
        catch (Exception ex)
        {
            SetError("删除笔记失败：" + ErrorMessage(ex));
        }
    }

    private async Task UnlinkNoteAsync(NoteDto note, NoteLink link)
    {
        try
        {
            await CoreAsync(() => App.Core.UnlinkNote(_projectId, note.Id, link.TargetType, link.TargetId));
            await LoadReadNotesAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = ArchiveOlderHint;
        }
        catch (Exception ex)
        {
            SetError("取消关联失败：" + ErrorMessage(ex));
        }
    }

    private async Task OpenNoteLinkDialogAsync(NoteDto note)
    {
        var typeBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        typeBox.Items.Add(new ComboBoxItem { Content = "证据卡", Tag = "evidence" });
        typeBox.Items.Add(new ComboBoxItem { Content = "材料", Tag = "material" });
        typeBox.Items.Add(new ComboBoxItem { Content = "文献", Tag = "paper" });
        var targetBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        var hint = Caption(string.Empty);
        var linkError = Caption(string.Empty, "EmberBrush");

        void PopulateTargets()
        {
            targetBox.Items.Clear();
            var type = (typeBox.SelectedItem as ComboBoxItem)?.Tag as string ?? "evidence";
            if (type == "evidence")
            {
                foreach (var card in _evidence)
                {
                    targetBox.Items.Add(new ComboBoxItem { Content = $"证据卡：{Shorten(card.Quote, 50)}", Tag = card.Id });
                }
            }
            else if (type == "material")
            {
                foreach (var material in _readMaterials)
                {
                    var label = string.IsNullOrWhiteSpace(material.FileName) ? MaterialKindLabel(material.Kind) : material.FileName;
                    targetBox.Items.Add(new ComboBoxItem { Content = $"{label}（{MaterialKindLabel(material.Kind)}）", Tag = material.Id });
                }
            }
            else
            {
                foreach (var paper in _papers)
                {
                    targetBox.Items.Add(new ComboBoxItem { Content = paper.Title, Tag = paper.Id });
                }
            }
            targetBox.SelectedIndex = targetBox.Items.Count > 0 ? 0 : -1;
            hint.Text = targetBox.Items.Count == 0 ? "当前没有可关联的目标。" : $"选择要关联到「{Shorten(note.Title, 30)}」的目标。";
        }

        typeBox.SelectionChanged += (_, _) => PopulateTargets();
        typeBox.SelectedIndex = 0;
        PopulateTargets();

        var content = new StackPanel { Spacing = 8 };
        content.Children.Add(captionBlock("关联到"));
        content.Children.Add(typeBox);
        content.Children.Add(captionBlock("目标"));
        content.Children.Add(targetBox);
        content.Children.Add(hint);
        content.Children.Add(linkError);
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "关联证据 / 材料 / 文献",
            Content = content,
            PrimaryButtonText = "关联",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        var selectedType = (typeBox.SelectedItem as ComboBoxItem)?.Tag as string;
        var selectedTarget = (targetBox.SelectedItem as ComboBoxItem)?.Tag as string;
        if (string.IsNullOrWhiteSpace(selectedType) || string.IsNullOrWhiteSpace(selectedTarget))
        {
            linkError.Text = "请选择一个目标。";
            return;
        }
        try
        {
            await CoreAsync(() => App.Core.LinkNote(_projectId, note.Id, selectedType, selectedTarget));
            await LoadReadNotesAsync();
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            if (ReadNotesFoldersText is not null) ReadNotesFoldersText.Text = ArchiveOlderHint;
        }
        catch (Exception ex)
        {
            SetError("关联失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // Glossary
    // -------------------------------------------------------------------------------------

    private async void OnReadGlossarySearchClick(object sender, RoutedEventArgs e) =>
        await LoadReadGlossaryAsync(ReadGlossaryQueryBox.Text.Trim());

    private async Task LoadReadGlossaryAsync(string? query)
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        try
        {
            _readGlossaryTerms = await CoreAsync(() => App.Core.ListGlossaryTerms(_projectId, string.IsNullOrWhiteSpace(query) ? null : query, 200));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _readGlossaryTerms = [];
            RenderReadGlossary(olderCore: true);
            return;
        }
        catch (Exception ex)
        {
            SetError("读取术语表失败：" + ErrorMessage(ex));
        }
        RenderReadGlossary();
    }

    private void RenderReadGlossary(bool olderCore = false)
    {
        if (ReadGlossaryPanel is null) return;
        ReadGlossaryPanel.Children.Clear();
        if (olderCore)
        {
            ReadGlossaryPanel.Children.Add(Caption("当前核心版本不支持术语表（需要 0.25.0）。"));
            return;
        }
        if (_readGlossaryTerms.Count == 0)
        {
            ReadGlossaryPanel.Children.Add(Caption("术语表是空的。点「添加术语」记录关键概念、别名与释义，并可关联来源文献/段落。"));
            return;
        }
        foreach (var term in _readGlossaryTerms)
        {
            var copy = term;
            var body = new StackPanel { Spacing = 4 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            header.Children.Add(Txt(copy.Term, "FormLabelTextStyle", wrap: false, selectable: true));
            if (copy.Aliases.Count > 0) header.Children.Add(Caption("别名：" + string.Join(" / ", copy.Aliases)));
            body.Children.Add(header);
            body.Children.Add(Txt(copy.Definition, "BodyTextStyle", selectable: true));
            var sourceParts = new List<string>();
            if (!string.IsNullOrWhiteSpace(copy.SourcePaperId)) sourceParts.Add($"文献 {PaperTitle(copy.SourcePaperId)}（{ShortHash(copy.SourcePaperId, 8)}）");
            if (!string.IsNullOrWhiteSpace(copy.SourcePassageId)) sourceParts.Add($"段落 {ShortHash(copy.SourcePassageId, 10)}");
            if (sourceParts.Count > 0) body.Children.Add(Caption("来源：" + string.Join(" · ", sourceParts)));
            body.Children.Add(Caption($"更新 {FormatLocalTime(copy.UpdatedAt)}"));
            body.Children.Add(ActionButton("删除", "GhostButtonStyle", async (_, _) =>
            {
                try
                {
                    await CoreAsync(() => App.Core.DeleteGlossaryTerm(_projectId, copy.Id));
                    await LoadReadGlossaryAsync(ReadGlossaryQueryBox?.Text?.Trim());
                }
                catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
                {
                    RenderReadGlossary(olderCore: true);
                }
                catch (Exception ex)
                {
                    SetError("删除术语失败：" + ErrorMessage(ex));
                }
            }));
            ReadGlossaryPanel.Children.Add(Card(body));
        }
    }

    private async void OnReadGlossaryAddClick(object sender, RoutedEventArgs e)
    {
        var termBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 160, PlaceholderText = "术语，例如：溶酶体膜透化（LMP）" };
        var definitionBox = new TextBox
        {
            Style = St("FieldTextBoxStyle"),
            AcceptsReturn = true,
            TextWrapping = TextWrapping.Wrap,
            MinHeight = 90,
            MaxLength = 2000,
            PlaceholderText = "本课题采用的释义"
        };
        var aliasesBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 400, PlaceholderText = "别名，用逗号分隔（可选）" };
        var paperBox = new ComboBox { Style = St("FieldComboBoxStyle"), HorizontalAlignment = HorizontalAlignment.Stretch };
        paperBox.Items.Add(new ComboBoxItem { Content = "不关联文献", Tag = string.Empty });
        foreach (var paper in _papers)
        {
            paperBox.Items.Add(new ComboBoxItem { Content = paper.Title, Tag = paper.Id });
        }
        paperBox.SelectedIndex = 0;
        var passageBox = new TextBox { Style = St("FieldTextBoxStyle"), MaxLength = 120, PlaceholderText = "来源段落 ID（可选，写出处时使用）" };
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "添加术语",
            Content = new ScrollViewer
            {
                MaxHeight = 520,
                VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
                Content = new StackPanel
                {
                    Spacing = 8,
                    Children =
                    {
                        captionBlock("术语"),
                        termBox,
                        captionBlock("释义"),
                        definitionBox,
                        captionBlock("别名（可选）"),
                        aliasesBox,
                        captionBlock("来源文献（可选）"),
                        paperBox,
                        captionBlock("来源段落 ID（可选）"),
                        passageBox
                    }
                }
            },
            PrimaryButtonText = "添加",
            CloseButtonText = "取消",
            DefaultButton = ContentDialogButton.Primary
        };
        if (await dialog.ShowAsync() != ContentDialogResult.Primary) return;
        if (string.IsNullOrWhiteSpace(termBox.Text) || string.IsNullOrWhiteSpace(definitionBox.Text))
        {
            SetError("添加术语失败：术语与释义都不能为空。");
            return;
        }
        try
        {
            var request = new GlossaryTermRequest
            {
                ProjectId = _projectId,
                Term = termBox.Text.Trim(),
                Definition = definitionBox.Text.Trim(),
                Aliases = ParseTags(aliasesBox.Text),
            };
            var paperId = (paperBox.SelectedItem as ComboBoxItem)?.Tag as string;
            if (!string.IsNullOrWhiteSpace(paperId)) request.SourcePaperId = paperId;
            if (!string.IsNullOrWhiteSpace(passageBox.Text)) request.SourcePassageId = passageBox.Text.Trim();
            await CoreAsync(() => App.Core.AddGlossaryTerm(request));
            await LoadReadGlossaryAsync(ReadGlossaryQueryBox?.Text?.Trim());
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            RenderReadGlossary(olderCore: true);
        }
        catch (Exception ex)
        {
            SetError("添加术语失败：" + ErrorMessage(ex));
        }
    }

    // -------------------------------------------------------------------------------------
    // Explain history
    // -------------------------------------------------------------------------------------

    private async void OnReadExplainHistoryRefreshClick(object sender, RoutedEventArgs e) =>
        await LoadReadExplainHistoryAsync();

    private async Task LoadReadExplainHistoryAsync()
    {
        if (string.IsNullOrEmpty(_projectId)) return;
        try
        {
            _readExplainHistory = await CoreAsync(() => App.Core.ListExplainHistory(_projectId, limit: 20));
        }
        catch (NativeCoreException ex) when (NativeCoreClient.IsOlderCore(ex))
        {
            _readExplainHistory = [];
            RenderReadExplainHistory(olderCore: true);
            return;
        }
        catch (Exception ex)
        {
            SetError("读取精讲历史失败：" + ErrorMessage(ex));
        }
        RenderReadExplainHistory();
    }

    private void RenderReadExplainHistory(bool olderCore = false)
    {
        if (ReadExplainHistoryPanel is null) return;
        ReadExplainHistoryPanel.Children.Clear();
        if (olderCore)
        {
            ReadExplainHistoryPanel.Children.Add(Caption("当前核心版本不支持精讲历史（需要 0.25.0）。"));
            return;
        }
        if (_readExplainHistory.Count == 0)
        {
            ReadExplainHistoryPanel.Children.Add(Caption("还没有精讲记录。在检索结果或 Copilot 里做「逐句精讲」后会出现在这里。"));
            return;
        }
        foreach (var entry in _readExplainHistory)
        {
            var copy = entry;
            var body = new StackPanel { Spacing = 4 };
            var header = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 8 };
            header.Children.Add(ChipView(ExplainKindLabel(copy.Kind), "IrisSoftBrush", "IrisDeepBrush"));
            header.Children.Add(Txt(Shorten(copy.Sentence, 120), "FormLabelTextStyle", selectable: true));
            body.Children.Add(header);
            body.Children.Add(Caption($"{FormatLocalTime(copy.CreatedAt)} · 模型 {Shorten(copy.ModelId, 40)} · {(copy.Verified ? "已校验" : "未校验")}" +
                (string.IsNullOrWhiteSpace(copy.PaperId) ? string.Empty : $" · 文献 {PaperTitle(copy.PaperId)}（{ShortHash(copy.PaperId, 8)}）") +
                (string.IsNullOrWhiteSpace(copy.PassageId) ? string.Empty : $" · 段落 {ShortHash(copy.PassageId, 10)}")));
            var actions = new StackPanel { Orientation = Orientation.Horizontal, Spacing = 6 };
            actions.Children.Add(ActionButton("查看", "SecondaryButtonStyle", async (_, _) => await ShowExplainEntryAsync(copy)));
            actions.Children.Add(ActionButton("回到原句", "GhostButtonStyle", async (_, _) => await LocateExplainSentenceAsync(copy)));
            body.Children.Add(actions);
            ReadExplainHistoryPanel.Children.Add(Card(body));
        }
    }

    private async Task ShowExplainEntryAsync(ExplainEntry entry)
    {
        var body = new StackPanel { Spacing = 8 };
        body.Children.Add(Txt(entry.Sentence, "QuoteTextStyle", selectable: true));
        body.Children.Add(Caption($"{ExplainKindLabel(entry.Kind)} · {FormatLocalTime(entry.CreatedAt)} · 模型 {entry.ModelId} · {(entry.Verified ? "已校验" : "未校验")}"));
        if (!string.IsNullOrWhiteSpace(entry.Background)) body.Children.Add(Caption("读者背景：" + entry.Background));
        body.Children.Add(new ScrollViewer
        {
            MaxHeight = 380,
            VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Content = Txt(string.IsNullOrWhiteSpace(entry.Answer) ? "（没有保存答案正文）" : entry.Answer, "BodyTextStyle", selectable: true)
        });
        var dialog = new ContentDialog
        {
            XamlRoot = XamlRoot,
            Title = "精讲 · " + ExplainKindLabel(entry.Kind),
            Content = body,
            PrimaryButtonText = "复制答案",
            SecondaryButtonText = "回到原句",
            CloseButtonText = "关闭",
            DefaultButton = ContentDialogButton.Close
        };
        var result = await dialog.ShowAsync();
        if (result == ContentDialogResult.Primary)
        {
            CopyTextToClipboard(entry.Answer);
            if (ReadExplainHistoryPanel is not null) ReadExplainHistoryPanel.Children.Insert(0, Caption("已复制答案到剪贴板。"));
        }
        else if (result == ContentDialogResult.Secondary)
        {
            await LocateExplainSentenceAsync(entry);
        }
    }

    private async Task LocateExplainSentenceAsync(ExplainEntry entry)
    {
        var sentence = entry.Sentence ?? string.Empty;
        if (string.IsNullOrWhiteSpace(sentence)) return;
        _readExplainHighlightPassageId = null;
        var existing = _readHits.FirstOrDefault(hit =>
            (!string.IsNullOrWhiteSpace(entry.PassageId) && hit.PassageId == entry.PassageId) || hit.Text.Contains(Shorten(sentence, 120), StringComparison.Ordinal));
        if (existing is not null)
        {
            _readExplainHighlightPassageId = existing.PassageId;
            ReadQueryBox.Text = Shorten(sentence, 200);
            ReadSearchStatusText.Text = $"已定位到原句所在段落（段落 #{existing.Ordinal + 1}）。";
            RenderReadResults();
            return;
        }

        ReadQueryBox.Text = sentence;
        if (_searchBusy) return;
        await RunReadSearchAsync(sentence, locateEntry: entry);
    }
}
