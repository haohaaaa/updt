import { createHash } from "node:crypto";
import { readFile, realpath, stat } from "node:fs/promises";
import path from "node:path";
import { z } from "zod";
import {
  checkMarkdownLinks,
  inspectMarkdown,
  normalizeMarkdown,
  type Task,
  type Verification,
  validateTask,
} from "./docs-markdown.ts";

export type TaskOperation =
  | {
      kind: "create";
      id: string;
      title: string;
      sectionLine: number;
      blockLine?: number;
    }
  | { kind: "rename"; id: string; title: string }
  | { kind: "ready" | "return" | "reopen"; id: string }
  | { kind: "verify"; id: string; record: Verification; returnToTodo: boolean };

export type TaskEditRequest =
  | { action: "files" }
  | { action: "inspect"; file: string }
  | {
      action: "prepare";
      file: string;
      revision: string;
      operation: TaskOperation;
    };

export interface TaskEditInspection {
  revision: string;
  sections: { title: string; line: number; blocks: number[] }[];
}

export interface TaskEditPlan {
  revision: string;
  start: number;
  end: number;
  text: string;
}

const id = z.string().regex(/^\S+$/u);
const title = z.string().regex(/\S/u);
const line = z.number().int().positive();
const operationSchema = z.discriminatedUnion("kind", [
  z.strictObject({
    kind: z.literal("create"),
    id,
    title,
    sectionLine: line,
    blockLine: line.optional(),
  }),
  z.strictObject({ kind: z.literal("rename"), id, title }),
  z.strictObject({ kind: z.enum(["ready", "return", "reopen"]), id }),
  z.strictObject({
    kind: z.literal("verify"),
    id,
    record: z.custom<Verification>(
      (value) => value !== null && typeof value === "object",
    ),
    returnToTodo: z.boolean(),
  }),
]);
const requestSchema = z.discriminatedUnion("action", [
  z.strictObject({ action: z.literal("files") }),
  z.strictObject({ action: z.literal("inspect"), file: z.string() }),
  z.strictObject({
    action: z.literal("prepare"),
    file: z.string(),
    revision: z.string(),
    operation: operationSchema,
  }),
]);

function revisionOf(source: string): string {
  return createHash("sha256").update(source).digest("hex");
}

function changeTask(
  task: Task | undefined,
  operation: Exclude<TaskOperation, { kind: "create" }>,
): Task {
  if (!task) throw new Error("任务已移除，请刷新。");
  switch (operation.kind) {
    case "rename":
      return { ...task, title: operation.title };
    case "ready":
      if (task.status === "todo")
        return { ...task, status: "pending_verification" };
      break;
    case "return":
      if (task.status === "pending_verification")
        return { ...task, status: "todo" };
      break;
    case "reopen":
      if (task.status === "done")
        return { ...task, status: "pending_verification" };
      break;
    case "verify":
      if (task.status === "pending_verification") {
        const status =
          operation.record.result === "passed"
            ? "done"
            : operation.returnToTodo
              ? "todo"
              : "pending_verification";
        return { ...task, status, verification: operation.record };
      }
      break;
  }
  throw new Error("任务状态已变化，刷新后重试。");
}

export function editSpecTask(
  folder: string,
  raw: Extract<TaskEditRequest, { action: "files" }>,
  files: string[],
  signal?: AbortSignal,
): Promise<string[]>;
export function editSpecTask(
  folder: string,
  raw: Extract<TaskEditRequest, { action: "inspect" }>,
  files: string[],
  signal?: AbortSignal,
): Promise<TaskEditInspection>;
export function editSpecTask(
  folder: string,
  raw: Extract<TaskEditRequest, { action: "prepare" }>,
  files: string[],
  signal?: AbortSignal,
): Promise<TaskEditPlan>;
export function editSpecTask(
  folder: string,
  raw: unknown,
  files: string[],
  signal?: AbortSignal,
): Promise<string[] | TaskEditInspection | TaskEditPlan>;
export async function editSpecTask(
  folder: string,
  raw: unknown,
  files: string[],
  signal?: AbortSignal,
) {
  signal?.throwIfAborted();
  const readOptions = { encoding: "utf8", signal } as const;
  const request = requestSchema.parse(raw);
  if (request.action === "files") {
    const present = await Promise.all(
      files.map(async (file) =>
        (
          await stat(path.resolve(folder, file)).catch(() => undefined)
        )?.isFile(),
      ),
    );
    signal?.throwIfAborted();
    return files.filter((_, index) => present[index]);
  }
  if (!files.includes(request.file))
    throw new Error("请选择仓库中的现有 SPEC 文件。");
  const root = await realpath(folder);
  async function localTarget(file: string): Promise<string> {
    const resolved = await realpath(path.resolve(root, file));
    const relative = path.relative(root, resolved);
    if (
      relative === ".." ||
      relative.startsWith(`..${path.sep}`) ||
      path.isAbsolute(relative)
    )
      throw new Error("目标路径在仓库之外。");
    return resolved;
  }

  const source = normalizeMarkdown(
    await readFile(await localTarget(request.file), readOptions),
  );
  const document = inspectMarkdown(source, true);
  const revision = revisionOf(source);
  if (request.action === "inspect") {
    return {
      revision,
      sections: document.sections.map(({ title, line }) => ({
        title,
        line,
        blocks: document.blocks
          .filter((block) => block.sectionLine === line)
          .map((block) => block.line),
      })),
    } satisfies TaskEditInspection;
  }
  if (revision !== request.revision)
    throw new Error("SPEC 文件在操作期间已修改，请重新打开表单。");
  const operation = request.operation;
  const documents = await Promise.all(
    files.map(async (file) => {
      if (file === request.file) return document;
      try {
        return inspectMarkdown(
          await readFile(await localTarget(file), readOptions),
          true,
        );
      } catch (error) {
        if ((error as NodeJS.ErrnoException).code === "ENOENT")
          return undefined;
        throw error;
      }
    }),
  );
  const matches = documents.flatMap(
    (entry) => entry?.tasks.filter((task) => task.id === operation.id) ?? [],
  );
  if (matches.length > (operation.kind === "create" ? 0 : 1))
    throw new Error(`任务 ID 已存在或重复 · ${operation.id}`);

  const block =
    operation.kind === "create"
      ? document.blocks.find(
          (entry) =>
            entry.line === operation.blockLine &&
            entry.sectionLine === operation.sectionLine,
        )
      : document.blocks.find((entry) =>
          entry.tasks.some((task) => task.id === operation.id),
        );
  const section = document.sections.find(
    (entry) =>
      entry.line ===
      (operation.kind === "create"
        ? operation.sectionLine
        : block?.sectionLine),
  );
  if (!section) throw new Error("无法定位任务或章节，请检查 SPEC 并刷新。");

  const nextSection = document.sections.find(
    (entry) => entry.start === section.end,
  );
  const firstIssue = document.diagnostics.find((issue) =>
    block
      ? issue.line === block.line
      : issue.line >= section.line &&
        issue.line < (nextSection?.line ?? Infinity),
  );
  if (firstIssue) throw new Error(firstIssue.message);
  if (
    operation.kind === "create" &&
    !block &&
    (operation.blockLine !== undefined ||
      document.blocks.some((entry) => entry.sectionLine === section.line))
  )
    throw new Error("请选择本章节的任务块。");

  const current = block?.tasks.find((task) => task.id === operation.id);
  const updated: Task =
    operation.kind === "create"
      ? { id: operation.id, title: operation.title, status: "todo" }
      : changeTask(current, operation);
  validateTask(updated);
  if (operation.kind === "verify" && operation.record.report) {
    const report = operation.record.report;
    if (
      /^(?:[a-z][a-z\d+.-]*:|\/\/)/iu.test(report) &&
      !/^https?:\/\//iu.test(report)
    )
      throw new Error("验收报告须使用仓库内路径或 HTTP(S) 链接。");
    const issues = await checkMarkdownLinks(
      request.file,
      [{ line: block?.line ?? section.line, href: report }],
      async (file, needsAnchors) => {
        try {
          const target = await localTarget(file);
          return needsAnchors
            ? inspectMarkdown(await readFile(target, readOptions), false)
                .anchors
            : (await stat(target)).isFile();
        } catch (error) {
          if ((error as NodeJS.ErrnoException).code === "ENOENT") return false;
          throw error;
        }
      },
    );
    if (issues[0]) throw new Error(issues[0].message);
  }

  const tasks =
    operation.kind === "create"
      ? [...(block?.tasks ?? []), updated]
      : block?.tasks.map((task) => (task.id === operation.id ? updated : task));
  const json = JSON.stringify({ tasks }, null, 2);
  let edit: TaskEditPlan;
  if (block) {
    edit = {
      revision,
      start: block.start,
      end: block.end,
      text: json
        .split("\n")
        .map((line) => block.indent + line)
        .join("\n"),
    };
  } else {
    const offset =
      /\n[ \t\n]*$/u.exec(source.slice(0, section.end))?.index ?? section.end;
    const separator =
      section.end < source.length && !source.slice(offset).startsWith("\n\n")
        ? "\n"
        : "";
    edit = {
      revision,
      start: offset,
      end: offset,
      text: `\n\n<!-- spec-tasks -->\n\`\`\`json\n${json}\n\`\`\`${separator || (offset === source.length ? "\n" : "")}`,
    };
  }
  const edited = inspectMarkdown(
    source.slice(0, edit.start) + edit.text + source.slice(edit.end),
    true,
  );
  if (
    !edited.tasks.some(
      (task) =>
        task.id === updated.id &&
        task.status === updated.status &&
        task.title === updated.title,
    )
  )
    throw new Error("无法生成有效的任务块，请检查章节格式。");
  signal?.throwIfAborted();
  return edit;
}
