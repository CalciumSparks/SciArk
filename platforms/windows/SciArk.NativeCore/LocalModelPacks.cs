using System.Diagnostics;
using System.Net.Http.Headers;
using System.Security.Cryptography;
using System.Text.Json;
using System.Text.Json.Serialization;
using Microsoft.ML.OnnxRuntime;
using Microsoft.ML.OnnxRuntime.Tensors;
using Microsoft.ML.Tokenizers;

namespace SciArk.NativeCore;

/// <summary>One pinned file of a local model pack.</summary>
public sealed class LocalModelPackFileStatus
{
    public string Name { get; set; } = string.Empty;
    public long Size { get; set; }
    public string Sha256 { get; set; } = string.Empty;
    public bool Present { get; set; }
    public string? Problem { get; set; }
}

/// <summary>Non-secret description + installation state of a local model pack.</summary>
public sealed class LocalModelPackStatus
{
    public string Id { get; set; } = string.Empty;
    public string DisplayName { get; set; } = string.Empty;
    public string Description { get; set; } = string.Empty;
    public string License { get; set; } = string.Empty;
    public string LicenseUrl { get; set; } = string.Empty;
    public string SourceUrl { get; set; } = string.Empty;
    public string Revision { get; set; } = string.Empty;
    public string ModelId { get; set; } = string.Empty;
    public int Dimensions { get; set; }
    public long TotalBytes { get; set; }
    /// <summary>not-installed | incomplete | installed | verified | corrupted</summary>
    public string State { get; set; } = "not-installed";
    public bool Installed { get; set; }
    /// <summary>True only when the current call actually re-hashed every file.</summary>
    public bool Verified { get; set; }
    public string Detail { get; set; } = string.Empty;
    public string Directory { get; set; } = string.Empty;
    public List<LocalModelPackFileStatus> Files { get; set; } = [];
}

public sealed class ModelPackProgress
{
    public string Stage { get; set; } = string.Empty;
    public string FileName { get; set; } = string.Empty;
    public int FileIndex { get; set; }
    public int FileCount { get; set; }
    public long DownloadedBytes { get; set; }
    public long FileBytes { get; set; }
    public long TotalDownloadedBytes { get; set; }
    public long TotalBytes { get; set; }
}

/// <summary>
/// Local model pack catalog + verified downloader + ONNX embedding runtime.
/// Files are downloaded on demand from pinned Hugging Face revisions into a per-user directory;
/// every file must match its pinned size and SHA-256 before it becomes visible to inference.
/// </summary>
public static class LocalModelPacks
{
    public const string EmbeddingPackId = "multilingual-e5-small-qint8";
    public const int MaxInputsPerCall = 32;
    public const int MaxInputChars = 8000;
    private const string Revision = "614241f622f53c4eeff9890bdc4f31cfecc418b3";
    private static readonly string[] RequiredFiles =
    [
        "config.json",
        "tokenizer_config.json",
        "special_tokens_map.json",
        "tokenizer.json",
        "model_qint8_avx512_vnni.onnx",
    ];
    private static readonly Dictionary<string, (long Size, string Sha256)> FileHashes = new(StringComparer.Ordinal)
    {
        ["config.json"] = (653, "bbb7c1333fc4b3e27fbc9cd5d2070aabcc1d4dfb99917c3633e772f97545a6b6"),
        ["tokenizer_config.json"] = (443, "a1d6bc8734a6f635dc158508bef000f8e2e5a759c7d92f984b2c86e5ff53425b"),
        ["special_tokens_map.json"] = (167, "d05497f1da52c5e09554c0cd874037a083e1dc1b9cfd48034d1c717f1afc07a7"),
        ["tokenizer.json"] = (17082730, "0b44a9d7b51c3c62626640cda0e2c2f70fdacdc25bbbd68038369d14ebdf4c39"),
        ["model_qint8_avx512_vnni.onnx"] = (118346824, "dd476dd0c2514e9b9be83aeb3853fac0763e0bdf4a71645407587d77c48a2d88"),
    };

    private sealed class PackDefinition
    {
        public string Id = EmbeddingPackId;
        public string DisplayName = "multilingual-e5-small · int8 嵌入模型";
        public string Description = "多语言句向量（384 维，查询/段落分别加 query:/passage: 前缀），用于课题语义检索；推理完全在本机 ONNX Runtime 执行。";
        public string License = "MIT";
        public string LicenseUrl = "https://huggingface.co/intfloat/multilingual-e5-small";
        public string SourceUrl = "https://huggingface.co/intfloat/multilingual-e5-small";
        public string ModelId = "multilingual-e5-small";
        public int Dimensions = 384;
    }

    private static readonly PackDefinition Definition = new();
    private const string ManifestName = "pack-manifest.json";

    private sealed class InstalledManifest
    {
        [JsonPropertyName("packId")] public string PackId { get; set; } = string.Empty;
        [JsonPropertyName("revision")] public string Revision { get; set; } = string.Empty;
        [JsonPropertyName("installedAt")] public string InstalledAt { get; set; } = string.Empty;
        [JsonPropertyName("files")] public Dictionary<string, string> Files { get; set; } = new();
    }

    /// <summary>Directory override: SCIARK_MODEL_PACK_DIR else %LOCALAPPDATA%\\SciArk\\model-packs.</summary>
    public static string PackRoot
    {
        get
        {
            var overrideDir = Environment.GetEnvironmentVariable("SCIARK_MODEL_PACK_DIR");
            if (!string.IsNullOrWhiteSpace(overrideDir)) return Path.GetFullPath(overrideDir);
            var local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
            return Path.Combine(local, "SciArk", "model-packs");
        }
    }

    private static string PackDirectory(string packId) => Path.Combine(PackRoot, packId);

    private static string FileUrl(string fileName) =>
        $"https://huggingface.co/intfloat/multilingual-e5-small/resolve/{Revision}/onnx/{fileName}";

    private static string Sha256File(string path)
    {
        using var stream = File.OpenRead(path);
        return Convert.ToHexString(SHA256.HashData(stream)).ToLowerInvariant();
    }

    private static InstalledManifest? ReadManifest(string directory)
    {
        var path = Path.Combine(directory, ManifestName);
        if (!File.Exists(path)) return null;
        try
        {
            var manifest = JsonSerializer.Deserialize<InstalledManifest>(File.ReadAllText(path));
            if (manifest is null || manifest.PackId != Definition.Id || manifest.Revision != Revision) return null;
            return manifest;
        }
        catch (JsonException)
        {
            return null;
        }
        catch (IOException)
        {
            return null;
        }
    }

    private static void WriteManifest(string directory)
    {
        var manifest = new InstalledManifest
        {
            PackId = Definition.Id,
            Revision = Revision,
            InstalledAt = DateTimeOffset.UtcNow.ToString("O"),
            Files = FileHashes.ToDictionary(kv => kv.Key, kv => kv.Value.Sha256),
        };
        var temp = Path.Combine(directory, ManifestName + ".tmp");
        File.WriteAllText(temp, JsonSerializer.Serialize(manifest, new JsonSerializerOptions { WriteIndented = true }));
        File.Move(temp, Path.Combine(directory, ManifestName), overwrite: true);
    }

    /// <summary>Quick status: checks presence and byte sizes; never claims a fresh hash verification.</summary>
    public static LocalModelPackStatus GetStatus(string packId)
    {
        if (!string.Equals(packId, Definition.Id, StringComparison.Ordinal))
        {
            return new LocalModelPackStatus
            {
                Id = packId,
                DisplayName = Definition.DisplayName,
                Description = Definition.Description,
                License = Definition.License,
                LicenseUrl = Definition.LicenseUrl,
                SourceUrl = Definition.SourceUrl,
                Revision = Revision,
                ModelId = Definition.ModelId,
                Dimensions = Definition.Dimensions,
                TotalBytes = FileHashes.Values.Sum(v => v.Size),
                State = "unknown-pack",
                Detail = "未知的本地模型包 id。",
            };
        }

        var directory = PackDirectory(packId);
        var status = BaseStatus(directory);
        var manifest = ReadManifest(directory);
        var allPresent = true;
        var anyPresent = false;
        var manifestValid = manifest is not null && manifest.Files.Count == FileHashes.Count;
        foreach (var name in RequiredFiles)
        {
            var (size, sha) = FileHashes[name];
            var path = Path.Combine(directory, name);
            var file = new LocalModelPackFileStatus { Name = name, Size = size, Sha256 = sha };
            if (File.Exists(path))
            {
                anyPresent = true;
                var actual = new FileInfo(path).Length;
                if (actual != size)
                {
                    allPresent = false;
                    file.Problem = $"大小不符：{actual} / {size} 字节";
                }
                else
                {
                    file.Present = true;
                    if (manifestValid && (!manifest!.Files.TryGetValue(name, out var recorded) || recorded != sha))
                    {
                        manifestValid = false;
                    }
                }
            }
            else
            {
                allPresent = false;
                file.Problem = "尚未下载";
            }
            status.Files.Add(file);
        }

        if (allPresent && manifestValid)
        {
            status.Installed = true;
            status.State = "installed";
            status.Detail = "已安装；安装/导入时已校验 SHA-256，可点「校验完整性」复验。";
        }
        else if (!anyPresent && manifest is null)
        {
            status.State = "not-installed";
            status.Detail = $"尚未安装，需要下载 {status.TotalBytes:N0} 字节（{RequiredFiles.Length} 个文件）。";
        }
        else if (anyPresent && manifest is null && status.Files.Any(f => !f.Present && f.Problem == "尚未下载"))
        {
            status.State = "incomplete";
            status.Detail = anyPresent && status.Files.All(f => f.Present || f.Problem == "尚未下载")
                ? "已有部分文件，安装尚未完成。"
                : "文件不完整或大小不符，可重新下载修复。";
        }
        else
        {
            status.State = "corrupted";
            status.Detail = "文件大小/清单不匹配；请重新下载或导入。";
        }
        return status;
    }

    private static LocalModelPackStatus BaseStatus(string directory) => new()
    {
        Id = Definition.Id,
        DisplayName = Definition.DisplayName,
        Description = Definition.Description,
        License = Definition.License,
        LicenseUrl = Definition.LicenseUrl,
        SourceUrl = Definition.SourceUrl,
        Revision = Revision,
        ModelId = Definition.ModelId,
        Dimensions = Definition.Dimensions,
        TotalBytes = FileHashes.Values.Sum(v => v.Size),
        Directory = directory,
    };

    public static IReadOnlyList<LocalModelPackStatus> ListStatuses() => [GetStatus(Definition.Id)];

    /// <summary>Re-hash every file and compare against the pinned catalog.</summary>
    public static LocalModelPackStatus VerifyPack(string packId)
    {
        var status = GetStatus(packId);
        if (!string.Equals(packId, Definition.Id, StringComparison.Ordinal)) return status;
        var directory = PackDirectory(packId);
        var allOk = true;
        var anyPresent = false;
        foreach (var file in status.Files) file.Problem = null;
        foreach (var file in status.Files)
        {
            var path = Path.Combine(directory, file.Name);
            if (!File.Exists(path))
            {
                allOk = false;
                file.Present = false;
                file.Problem = "缺少文件";
                continue;
            }
            anyPresent = true;
            var actualSize = new FileInfo(path).Length;
            if (actualSize != file.Size)
            {
                allOk = false;
                file.Present = false;
                file.Problem = $"大小不符：{actualSize} / {file.Size} 字节";
                continue;
            }
            var actualSha = Sha256File(path);
            if (!string.Equals(actualSha, file.Sha256, StringComparison.Ordinal))
            {
                allOk = false;
                file.Present = false;
                file.Problem = "SHA-256 不匹配";
            }
            else
            {
                file.Present = true;
            }
        }
        var manifest = ReadManifest(directory);
        var manifestOk = manifest is not null && manifest.Files.Count == FileHashes.Count;
        if (allOk && manifestOk)
        {
            status.Installed = true;
            status.Verified = true;
            status.State = "verified";
            status.Detail = "全部文件 SHA-256 与固定版本一致。";
        }
        else if (!anyPresent && manifest is null)
        {
            status.Installed = false;
            status.Verified = false;
            status.State = "not-installed";
            status.Detail = "尚未安装。";
        }
        else
        {
            status.Installed = false;
            status.Verified = false;
            status.State = "corrupted";
            status.Detail = "校验失败：" + string.Join("；", status.Files.Where(f => f.Problem is not null).Select(f => $"{f.Name} {f.Problem}"));
        }
        return status;
    }

    /// <summary>
    /// Download every pinned file into the pack directory. Existing files with matching size and
    /// SHA-256 are reused. A file only gets its final name after full verification.
    /// </summary>
    public static async Task<LocalModelPackStatus> DownloadPackAsync(
        string packId,
        IProgress<ModelPackProgress>? progress = null,
        CancellationToken cancellationToken = default)
    {
        if (!string.Equals(packId, Definition.Id, StringComparison.Ordinal))
            throw new ArgumentException("未知的本地模型包 id。", nameof(packId));
        var directory = PackDirectory(packId);
        Directory.CreateDirectory(directory);
        UnloadRuntime(directory);
        var totalBytes = FileHashes.Values.Sum(v => v.Size);
        long completedBytes = 0;
        var index = 0;
        using var handler = new HttpClientHandler { AllowAutoRedirect = true, MaxAutomaticRedirections = 5 };
        using var http = new HttpClient(handler) { Timeout = TimeSpan.FromMinutes(30) };
        http.DefaultRequestHeaders.UserAgent.Add(new ProductInfoHeaderValue("SciArk", "0.22"));
        foreach (var name in RequiredFiles)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var (size, sha) = FileHashes[name];
            var finalPath = Path.Combine(directory, name);
            if (File.Exists(finalPath) && new FileInfo(finalPath).Length == size && Sha256File(finalPath) == sha)
            {
                completedBytes += size;
                progress?.Report(new ModelPackProgress
                {
                    Stage = "cached", FileName = name, FileIndex = index, FileCount = RequiredFiles.Length,
                    DownloadedBytes = size, FileBytes = size, TotalDownloadedBytes = completedBytes, TotalBytes = totalBytes,
                });
                index++;
                continue;
            }

            var partPath = finalPath + ".part";
            if (File.Exists(partPath)) File.Delete(partPath);
            progress?.Report(new ModelPackProgress
            {
                Stage = "downloading", FileName = name, FileIndex = index, FileCount = RequiredFiles.Length,
                DownloadedBytes = 0, FileBytes = size, TotalDownloadedBytes = completedBytes, TotalBytes = totalBytes,
            });
            using var response = await http.GetAsync(FileUrl(name), HttpCompletionOption.ResponseHeadersRead, cancellationToken).ConfigureAwait(false);
            if (!response.IsSuccessStatusCode)
                throw new IOException($"下载 {name} 失败：HTTP {(int)response.StatusCode}");
            if (response.RequestMessage?.RequestUri?.Scheme != Uri.UriSchemeHttps)
                throw new IOException("模型下载被重定向到非 HTTPS 地址，已拒绝。");
            var contentLength = response.Content.Headers.ContentLength;
            if (contentLength is { } cl && cl != size)
                throw new InvalidDataException($"下载 {name} 的 Content-Length {cl} 与锁定大小 {size} 不符。");

            long fileRead = 0;
            var lastReport = Stopwatch.StartNew();
            string actualSha;
            using (var hash = IncrementalHash.CreateHash(HashAlgorithmName.SHA256))
            using (var input = await response.Content.ReadAsStreamAsync(cancellationToken).ConfigureAwait(false))
            using (var output = new FileStream(partPath, FileMode.CreateNew, FileAccess.Write, FileShare.None, 81920, useAsync: true))
            {
                var buffer = new byte[81920];
                while (true)
                {
                    var read = await input.ReadAsync(buffer.AsMemory(0, buffer.Length), cancellationToken).ConfigureAwait(false);
                    if (read == 0) break;
                    fileRead += read;
                    if (fileRead > size) throw new InvalidDataException($"下载 {name} 超过锁定大小 {size} 字节。");
                    hash.AppendData(buffer, 0, read);
                    await output.WriteAsync(buffer.AsMemory(0, read), cancellationToken).ConfigureAwait(false);
                    if (lastReport.ElapsedMilliseconds >= 120)
                    {
                        lastReport.Restart();
                        progress?.Report(new ModelPackProgress
                        {
                            Stage = "downloading", FileName = name, FileIndex = index, FileCount = RequiredFiles.Length,
                            DownloadedBytes = fileRead, FileBytes = size, TotalDownloadedBytes = completedBytes + fileRead, TotalBytes = totalBytes,
                        });
                    }
                }
                actualSha = Convert.ToHexString(hash.GetHashAndReset()).ToLowerInvariant();
            }
            if (fileRead != size)
                throw new InvalidDataException($"下载 {name} 不完整：{fileRead} / {size} 字节。");
            if (actualSha != sha)
                throw new InvalidDataException($"{name} SHA-256 校验失败：期望 {sha}，得到 {actualSha}。");
            File.Move(partPath, finalPath, overwrite: true);
            completedBytes += size;
            progress?.Report(new ModelPackProgress
            {
                Stage = "verified", FileName = name, FileIndex = index, FileCount = RequiredFiles.Length,
                DownloadedBytes = size, FileBytes = size, TotalDownloadedBytes = completedBytes, TotalBytes = totalBytes,
            });
            index++;
        }
        WriteManifest(directory);
        progress?.Report(new ModelPackProgress { Stage = "complete", FileCount = RequiredFiles.Length, FileIndex = RequiredFiles.Length, TotalDownloadedBytes = totalBytes, TotalBytes = totalBytes });
        return VerifyPack(packId);
    }

    /// <summary>Install from already-downloaded files (offline import / tests); hashes are still verified.</summary>
    public static LocalModelPackStatus ImportFromDirectory(string packId, string sourceDirectory, IProgress<ModelPackProgress>? progress = null, CancellationToken cancellationToken = default)
    {
        if (!string.Equals(packId, Definition.Id, StringComparison.Ordinal))
            throw new ArgumentException("未知的本地模型包 id。", nameof(packId));
        var directory = PackDirectory(packId);
        Directory.CreateDirectory(directory);
        UnloadRuntime(directory);
        var totalBytes = FileHashes.Values.Sum(v => v.Size);
        long completed = 0;
        var index = 0;
        foreach (var name in RequiredFiles)
        {
            cancellationToken.ThrowIfCancellationRequested();
            var (size, sha) = FileHashes[name];
            var source = Path.Combine(sourceDirectory, name);
            if (!File.Exists(source)) throw new FileNotFoundException($"缺少源文件 {name}", source);
            if (new FileInfo(source).Length != size) throw new InvalidDataException($"源文件 {name} 大小不符。");
            var target = Path.Combine(directory, name);
            var part = target + ".part";
            if (File.Exists(part)) File.Delete(part);
            File.Copy(source, part, overwrite: true);
            var actualSha = Sha256File(part);
            if (actualSha != sha)
            {
                File.Delete(part);
                throw new InvalidDataException($"源文件 {name} SHA-256 不匹配。");
            }
            File.Move(part, target, overwrite: true);
            completed += size;
            progress?.Report(new ModelPackProgress
            {
                Stage = "verified", FileName = name, FileIndex = index, FileCount = RequiredFiles.Length,
                DownloadedBytes = size, FileBytes = size, TotalDownloadedBytes = completed, TotalBytes = totalBytes,
            });
            index++;
        }
        WriteManifest(directory);
        return VerifyPack(packId);
    }

    public static LocalModelPackStatus DeletePack(string packId)
    {
        if (!string.Equals(packId, Definition.Id, StringComparison.Ordinal))
            throw new ArgumentException("未知的本地模型包 id。", nameof(packId));
        var directory = PackDirectory(packId);
        var root = Path.GetFullPath(PackRoot).TrimEnd(Path.DirectorySeparatorChar) + Path.DirectorySeparatorChar;
        var full = Path.GetFullPath(directory);
        if (!full.StartsWith(root, StringComparison.OrdinalIgnoreCase))
            throw new InvalidOperationException("模型包目录不在受管根目录内，拒绝删除。");
        UnloadRuntime(directory);
        if (Directory.Exists(directory)) Directory.Delete(directory, recursive: true);
        return GetStatus(packId);
    }

    // ------------------------------------------------------------------------------------
    // ONNX Runtime embedding (multilingual-e5-small, mean pooling + L2 normalisation)
    // ------------------------------------------------------------------------------------

    private static readonly object RuntimeGate = new();
    private static readonly Dictionary<string, LocalE5Runtime> Runtimes = new(StringComparer.OrdinalIgnoreCase);

    private sealed class LocalE5Runtime : IDisposable
    {
        public SentencePieceTokenizer Tokenizer { get; }
        public InferenceSession Session { get; }
        public LocalE5Runtime(string tokenizerPath, string modelPath)
        {
            var specials = new Dictionary<string, int> { ["<s>"] = 0, ["<pad>"] = 1, ["</s>"] = 2, ["<unk>"] = 3, ["<mask>"] = 4 };
            using (var stream = File.OpenRead(tokenizerPath))
            {
                Tokenizer = SentencePieceTokenizer.CreateFromTokenizerJson(stream, addBeginningOfSentence: true, addEndOfSentence: true, specialTokens: specials);
            }
            var options = new SessionOptions { GraphOptimizationLevel = GraphOptimizationLevel.ORT_ENABLE_ALL };
            options.IntraOpNumThreads = Math.Clamp(Environment.ProcessorCount / 2, 1, 4);
            Session = new InferenceSession(modelPath, options);
        }
        public void Dispose() => Session.Dispose();
    }

    private static void UnloadRuntime(string directory)
    {
        lock (RuntimeGate)
        {
            var key = Path.GetFullPath(directory);
            if (Runtimes.Remove(key, out var runtime)) runtime.Dispose();
        }
    }

    private static LocalE5Runtime GetRuntime(string packId)
    {
        var directory = Path.GetFullPath(PackDirectory(packId));
        var verified = VerifyPack(packId);
        if (!verified.Installed || !verified.Verified)
            throw new InvalidOperationException("本地模型包不可用：" + verified.Detail + " 请在「模型与隐私」安装或校验模型包。");
        lock (RuntimeGate)
        {
            if (Runtimes.TryGetValue(directory, out var cached)) return cached;
            var runtime = new LocalE5Runtime(
                Path.Combine(directory, "tokenizer.json"),
                Path.Combine(directory, "model_qint8_avx512_vnni.onnx"));
            Runtimes[directory] = runtime;
            return runtime;
        }
    }

    /// <summary>Run local e5-small embeddings. Inputs are already prefixed by the caller (query:/passage:).</summary>
    public static float[][] Embed(string modelIdOrPackId, IReadOnlyList<string> inputs, int? dimensions = null, CancellationToken cancellationToken = default)
    {
        ArgumentNullException.ThrowIfNull(inputs);
        if (modelIdOrPackId is not (EmbeddingPackId or "multilingual-e5-small"))
            throw new ArgumentException($"未知的本地嵌入模型 id '{modelIdOrPackId}'；请填写模型包 id {EmbeddingPackId}。", nameof(modelIdOrPackId));
        if (inputs.Count == 0 || inputs.Count > MaxInputsPerCall)
            throw new ArgumentException($"本地嵌入每次需要 1..{MaxInputsPerCall} 条输入。", nameof(inputs));
        if (dimensions is { } dim && dim != Definition.Dimensions)
            throw new ArgumentException($"本地 e5-small 固定输出 {Definition.Dimensions} 维；请清空 dimensions 或填 {Definition.Dimensions}。", nameof(dimensions));
        var runtime = GetRuntime(EmbeddingPackId);
        var vectors = new float[inputs.Count][];
        lock (runtime)
        {
            for (var index = 0; index < inputs.Count; index++)
            {
                cancellationToken.ThrowIfCancellationRequested();
                var text = inputs[index] ?? throw new ArgumentException("嵌入输入不能为 null。", nameof(inputs));
                if (text.Length > MaxInputChars)
                    throw new ArgumentException($"本地嵌入单条输入最多 {MaxInputChars} 字符。", nameof(inputs));
                var ids = runtime.Tokenizer.EncodeToIds(text, addBeginningOfSentence: true, addEndOfSentence: true).ToList();
                if (ids.Count > 512)
                {
                    ids = ids.Take(511).ToList();
                    ids.Add(2);
                }
                var n = ids.Count;
                if (n < 2) throw new InvalidOperationException("文本分词后为空，无法生成嵌入。");
                var inputIds = new DenseTensor<long>(new[] { 1, n });
                var attention = new DenseTensor<long>(new[] { 1, n });
                var tokenTypes = new DenseTensor<long>(new[] { 1, n });
                for (var t = 0; t < n; t++)
                {
                    inputIds[0, t] = ids[t];
                    attention[0, t] = 1;
                    tokenTypes[0, t] = 0;
                }
                cancellationToken.ThrowIfCancellationRequested();
                var feeds = new List<NamedOnnxValue>
                {
                    NamedOnnxValue.CreateFromTensor("input_ids", inputIds),
                    NamedOnnxValue.CreateFromTensor("attention_mask", attention),
                    NamedOnnxValue.CreateFromTensor("token_type_ids", tokenTypes),
                };
                using var results = runtime.Session.Run(feeds);
                var output = results.FirstOrDefault(item => item.Name == "last_hidden_state") ?? results.First();
                var hidden = output.AsTensor<float>();
                var hiddenDim = hidden.Dimensions[2];
                var pooled = new float[hiddenDim];
                for (var t = 0; t < n; t++)
                {
                    for (var d = 0; d < hiddenDim; d++) pooled[d] += hidden[0, t, d];
                }
                double norm = 0;
                for (var d = 0; d < hiddenDim; d++)
                {
                    pooled[d] /= n;
                    norm += pooled[d] * (double)pooled[d];
                }
                norm = Math.Sqrt(norm);
                if (!(norm > 1e-12) || double.IsNaN(norm) || double.IsInfinity(norm))
                    throw new InvalidOperationException("本地嵌入输出范数为零，已拒绝。");
                for (var d = 0; d < hiddenDim; d++) pooled[d] = (float)(pooled[d] / norm);
                vectors[index] = pooled;
            }
        }
        return vectors;
    }
}
