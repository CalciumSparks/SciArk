using System.Text.Json.Serialization;

namespace SciArk.NativeCore;

/// <summary>
/// Result of <c>papers.importPdf</c> (core 0.6.0 / M2.2). The core copies the selected PDF into its
/// attachments directory and either inserts a new paper row or attaches the PDF to an existing one
/// matched by DOI/title; <see cref="Duplicate"/> says which path it took.
/// </summary>
public sealed class PdfImportResult
{
    [JsonPropertyName("paperId")]
    public string PaperId { get; set; } = string.Empty;

    [JsonPropertyName("title")]
    public string Title { get; set; } = string.Empty;

    [JsonPropertyName("hasPdf")]
    public bool HasPdf { get; set; }

    [JsonPropertyName("pdfSize")]
    public long PdfSize { get; set; }

    [JsonPropertyName("duplicate")]
    public bool Duplicate { get; set; }
}

/// <summary>
/// Result of <c>papers.pdf</c>: the local path of the stored copy, its size and file name. The path is
/// owned by the core; clients must treat it as read-only and never move or delete it.
/// </summary>
public sealed class PaperPdfResult
{
    [JsonPropertyName("path")]
    public string Path { get; set; } = string.Empty;

    [JsonPropertyName("size")]
    public long Size { get; set; }

    [JsonPropertyName("fileName")]
    public string FileName { get; set; } = string.Empty;
}
