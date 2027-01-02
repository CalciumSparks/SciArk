import { desktopApi, fileToBase64, invokeCore, isTauriRuntime } from './core';

export interface FileImportOutcome {
  ok: boolean;
  fileName: string;
  message: string;
  paperId?: string;
}

export const SUPPORTED_IMPORT_EXTENSIONS = [
  '.pdf',
  '.docx',
  '.ris',
  '.bib',
  '.bibtex',
  '.md',
  '.markdown',
  '.txt',
  '.json',
];

function extOf(name: string): string {
  const idx = name.lastIndexOf('.');
  return idx >= 0 ? name.slice(idx + 1).toLowerCase() : '';
}

function baseNameOf(path: string): string {
  const parts = path.split(/[/\\]/);
  return parts[parts.length - 1] || path;
}

async function postImportSync(projectId: string): Promise<void> {
  try {
    await invokeCore('index.sync', { projectId });
  } catch {
    // Non-fatal: indexing can be retried later in the Reading workbench.
  }
  window.dispatchEvent(new CustomEvent('sciark:refresh'));
}

/**
 * Import a file picked via `<input type="file">` or browser drag-and-drop.
 */
export async function importBrowserFile(
  projectId: string,
  file: File,
): Promise<FileImportOutcome> {
  if (!isTauriRuntime()) {
    return { ok: false, fileName: file.name, message: '浏览器预览模式暂不支持写入本地课题库。' };
  }
  const ext = extOf(file.name);
  try {
    if (ext === 'pdf') {
      const base64 = await fileToBase64(file);
      const res = await desktopApi.importUploadedFile(projectId, file.name, base64, 'paper_pdf');
      const paperId = typeof res.paperId === 'string' ? res.paperId : typeof res.id === 'string' ? res.id : undefined;
      await postImportSync(projectId);
      return {
        ok: true,
        fileName: file.name,
        paperId,
        message: res.duplicate
          ? `已关联至已有文献：${String(res.title ?? file.name)}`
          : `已导入 PDF 文献：${String(res.title ?? file.name)}`,
      };
    }
    if (ext === 'docx') {
      const base64 = await fileToBase64(file);
      await desktopApi.importUploadedFile(projectId, file.name, base64, 'material');
      await postImportSync(projectId);
      return { ok: true, fileName: file.name, message: `已导入 DOCX 材料：${file.name}` };
    }
    if (ext === 'ris') {
      const text = await file.text();
      const res = await invokeCore<{ imported?: number; duplicates?: number; parsed?: number }>(
        'papers.importRis',
        {
          projectId,
          ris: text,
          source: 'ris-import',
          tags: ['Imported'],
        },
      );
      await postImportSync(projectId);
      return {
        ok: true,
        fileName: file.name,
        message: `RIS 导入完成：新导入 ${res.imported ?? 0} 条，重复 ${res.duplicates ?? 0} 条。`,
      };
    }
    if (ext === 'bib' || ext === 'bibtex' || ext === 'md' || ext === 'markdown' || ext === 'txt') {
      const text = await file.text();
      const format = ext === 'bibtex' ? 'bib' : ext === 'markdown' ? 'md' : ext;
      await invokeCore('materials.import', {
        projectId,
        format,
        fileName: file.name,
        text,
      });
      await postImportSync(projectId);
      return { ok: true, fileName: file.name, message: `已导入 ${format.toUpperCase()}：${file.name}` };
    }
    if (ext === 'json') {
      const text = await file.text();
      const res = await invokeCore<{ imported?: number; skipped?: number }>('migrate.zotero', {
        projectId,
        cslJson: text,
      });
      await postImportSync(projectId);
      return {
        ok: true,
        fileName: file.name,
        message: `Zotero CSL-JSON 导入完成：新增 ${res.imported ?? 0} 条，跳过 ${res.skipped ?? 0} 条。`,
      };
    }
    return {
      ok: false,
      fileName: file.name,
      message: `暂不支持的文件格式（.${ext || 'unknown'}），支持 PDF / DOCX / RIS / BibTeX / MD / TXT / CSL-JSON。`,
    };
  } catch (e) {
    return { ok: false, fileName: file.name, message: `导入 ${file.name} 失败：${String(e)}` };
  }
}

/**
 * Import a file directly from a native absolute path (Tauri OS drag-and-drop).
 */
export async function importLocalPath(
  projectId: string,
  filePath: string,
): Promise<FileImportOutcome> {
  const fileName = baseNameOf(filePath);
  const ext = extOf(fileName);
  if (!isTauriRuntime()) {
    return { ok: false, fileName, message: '浏览器预览模式暂不支持写入本地课题库。' };
  }
  try {
    if (ext === 'pdf') {
      const res = await invokeCore<{ title?: string; duplicate?: boolean; paperId?: string; id?: string }>(
        'papers.importPdf',
        { projectId, sourcePath: filePath },
      );
      await postImportSync(projectId);
      return {
        ok: true,
        fileName,
        paperId: res.paperId ?? res.id,
        message: res.duplicate
          ? `已关联至已有文献：${res.title ?? fileName}`
          : `已导入 PDF 文献：${res.title ?? fileName}`,
      };
    }
    if (ext === 'docx') {
      await invokeCore('materials.import', {
        projectId,
        format: 'docx',
        fileName,
        sourcePath: filePath,
      });
      await postImportSync(projectId);
      return { ok: true, fileName, message: `已导入 DOCX 材料：${fileName}` };
    }
    if (ext === 'ris') {
      const res = await desktopApi.importRisFile(projectId, filePath);
      await postImportSync(projectId);
      return {
        ok: true,
        fileName,
        message: `RIS 导入完成：新导入 ${Number(res.imported ?? 0)} 条，重复 ${Number(res.duplicates ?? 0)} 条。`,
      };
    }
    if (ext === 'bib' || ext === 'bibtex' || ext === 'md' || ext === 'markdown' || ext === 'txt') {
      const format = ext === 'bibtex' ? 'bib' : ext === 'markdown' ? 'md' : ext;
      await invokeCore('materials.import', {
        projectId,
        format,
        fileName,
        sourcePath: filePath,
      });
      await postImportSync(projectId);
      return { ok: true, fileName, message: `已导入 ${format.toUpperCase()}：${fileName}` };
    }
    return {
      ok: false,
      fileName,
      message: `暂不支持拖入格式：.${ext || 'unknown'}`,
    };
  } catch (e) {
    return { ok: false, fileName, message: `导入 ${fileName} 失败：${String(e)}` };
  }
}

export async function importMultipleBrowserFiles(
  projectId: string,
  files: FileList | File[],
): Promise<FileImportOutcome[]> {
  const list = Array.from(files);
  const outcomes: FileImportOutcome[] = [];
  for (const file of list) {
    outcomes.push(await importBrowserFile(projectId, file));
  }
  return outcomes;
}
