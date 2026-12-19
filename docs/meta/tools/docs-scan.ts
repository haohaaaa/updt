import { execFile } from "node:child_process";
import { readFile, stat } from "node:fs/promises";
import path from "node:path";
import { promisify } from "node:util";
import { checkMarkdownLinks, inspectMarkdown } from "./docs-markdown.ts";

const exec = promisify(execFile);

export async function listMarkdown(
  folder: string,
  options: { env?: NodeJS.ProcessEnv; signal?: AbortSignal } = {},
) {
  const { stdout } = await exec(
    "git",
    [
      "ls-files",
      "-z",
      "--cached",
      "--others",
      "--exclude-standard",
      "--",
      "*.md",
    ],
    {
      cwd: folder,
      ...options,
      maxBuffer: 8 * 1024 * 1024,
      timeout: 30_000,
      windowsHide: true,
    },
  );
  return [...new Set(stdout.split("\0").filter(Boolean))].sort();
}

async function optionalFile<T>(operation: () => Promise<T>) {
  try {
    return await operation();
  } catch (error) {
    if (
      typeof error === "object" &&
      error &&
      "code" in error &&
      (error.code === "ENOENT" || error.code === "ENOTDIR")
    )
      return undefined;
    throw error;
  }
}

export function isSpec(file: string): boolean {
  return file.endsWith("-SPEC.md");
}

export function isManagedDocument(
  file: string,
  config: { files: string[]; directories: string[] },
): boolean {
  return (
    isSpec(file) ||
    config.files.includes(file) ||
    config.directories.some((directory) => file.startsWith(`${directory}/`))
  );
}

export async function scanDocs(
  folder: string,
  files: string[],
  checkLinks: boolean,
  signal?: AbortSignal,
) {
  const documents = new Map<
    string,
    Promise<ReturnType<typeof inspectMarkdown> | undefined>
  >();
  function getDocument(file: string) {
    let document = documents.get(file);
    if (!document) {
      document = optionalFile(() =>
        readFile(path.resolve(folder, file), { encoding: "utf8", signal }),
      ).then((source) =>
        source === undefined
          ? undefined
          : inspectMarkdown(source, isSpec(file)),
      );
      documents.set(file, document);
    }
    return document;
  }
  async function getTarget(file: string, needsAnchors: boolean) {
    signal?.throwIfAborted();
    if (needsAnchors) return (await getDocument(file))?.anchors ?? false;
    return Boolean(await optionalFile(() => stat(path.resolve(folder, file))));
  }
  const results = await Promise.all(
    files.map(async (file) => {
      const document = await getDocument(file);
      if (!document) return { file, diagnostics: [], tasks: [] };
      const diagnostics = checkLinks
        ? [
            ...document.diagnostics,
            ...(await checkMarkdownLinks(file, document.links, getTarget)),
          ]
        : document.diagnostics;
      return { file, diagnostics, tasks: document.tasks };
    }),
  );
  signal?.throwIfAborted();
  const diagnostics: { file: string; line: number; message: string }[] = [];
  const taskLocations = new Map<string, { file: string; line: number }>();
  for (const { file, diagnostics: issues, tasks } of results) {
    for (const { id, line } of tasks) {
      const first = taskLocations.get(id);
      if (first) {
        issues.push({
          line,
          message: `Duplicate task ID ${JSON.stringify(id)} (first declared at ${first.file}:${first.line}).`,
        });
      } else {
        taskLocations.set(id, { file, line });
      }
    }
    for (const { line, message } of issues.sort((a, b) => a.line - b.line)) {
      diagnostics.push({ file, line, message });
    }
  }
  return {
    checkedDocuments: documents.size,
    diagnostics,
    tasks: results.flatMap(({ file, tasks }) =>
      tasks.map((task) => ({ file, ...task })),
    ),
  };
}
