import path from "node:path";
import { load } from "cheerio";
// @ts-expect-error Monaco does not declare types for its internal Markdown lexer.
import { lexer as markedLexer } from "monaco-editor/base/common/marked/marked.js";
import { z } from "zod";
import schema from "../spec-tasks.schema.json" with { type: "json" };

interface Token {
  type: string;
  raw: string;
  text?: string;
  href?: string;
  block?: boolean;
  tokens?: Token[];
  items?: Token[];
  header?: { tokens: Token[] }[];
  rows?: { tokens: Token[] }[][];
}

const lexer: (source: string) => Token[] = markedLexer;
const taskSchema = z.fromJSONSchema(
  schema as unknown as Parameters<typeof z.fromJSONSchema>[0],
);
export type TaskStatus = "todo" | "pending_verification" | "done";
export const taskStatuses =
  schema.properties.tasks.items.properties.status.enum;
export const openTaskStatuses = taskStatuses.filter(
  (status) => status !== "done",
);
export const verificationKinds =
  schema.properties.tasks.items.properties.verification.oneOf.map(
    (variant) => variant.properties.kind.const,
  );

export type Verification =
  | {
      kind: "automated";
      result: "passed" | "failed";
      command: string;
      verifiedAt: string;
      report?: string;
    }
  | {
      kind: "manual";
      result: "passed" | "failed";
      verifiedBy: string;
      note: string;
      verifiedAt: string;
      report?: string;
    };

export interface Task {
  id: string;
  title: string;
  status: TaskStatus;
  verification?: Verification;
}

export interface Diagnostic {
  line: number;
  message: string;
}

type TaskBlock = { tasks: Task[] } | { errors: string[] };
const taskMarker = /^ {0,3}<!-- spec-tasks -->[ \t]*$/u;

export function normalizeMarkdown(source: string): string {
  return source.replace(/^\uFEFF/u, "").replaceAll(/\r\n?/gu, "\n");
}

export function validateTask(task: Task): void {
  const result = taskSchema.safeParse({ tasks: [task] });
  if (!result.success) throw new Error(result.error.issues[0]?.message);
  if (task.status === "done" && task.verification?.result !== "passed")
    throw new Error("已完成任务需要通过的验收记录。");
}

function readTaskBlock(marker: Token, code: Token | undefined): TaskBlock {
  const opening = /^ {0,3}(`{3,}|~{3,})json[ \t]*\n/u.exec(
    code?.raw ?? "",
  )?.[1];
  const closing = /\n {0,3}(`{3,}|~{3,})[ \t]*\n*$/u.exec(code?.raw ?? "")?.[1];
  if (
    !taskMarker.test(marker.raw.replace(/\n$/u, "")) ||
    code?.type !== "code" ||
    !opening ||
    !closing?.startsWith(opening)
  ) {
    return {
      errors: ["Expected a closed JSON fence immediately after spec-tasks."],
    };
  }

  let value: unknown;
  try {
    value = JSON.parse(code.text ?? "");
  } catch {
    return { errors: ["Spec task block contains invalid JSON."] };
  }
  const parsed = taskSchema.safeParse(value);
  if (!parsed.success) {
    return {
      errors: parsed.error.issues.map((issue) => {
        const field = issue.path.map(String).join(".") || "tasks block";
        return `${field}: ${issue.message}`;
      }),
    };
  }

  // The JSON Schema validates the fields consumed by the query.
  return parsed.data as { tasks: Task[] };
}

function childTokenLists(token: Token): Token[][] {
  if (token.header && token.rows) {
    return [token.header, ...token.rows].flat().map((cell) => cell.tokens);
  }
  return [token.tokens ?? token.items ?? []];
}

function headingText(token: Token): string {
  if (token.type === "html") return "";
  if (token.tokens) return token.tokens.map(headingText).join("");
  if (token.type === "codespan") return token.text ?? "";
  if (token.type === "br") return " ";
  const escapedText = (token.text ?? "").replaceAll("<", "&lt;");
  return load(escapedText, {}, false).root().text();
}

export function inspectMarkdown(markdown: string, isSpec: boolean) {
  const source = normalizeMarkdown(markdown);
  const tokens = lexer(source);
  const anchors = new Set<string>();
  const headingAnchors = new Set<string>();
  const links: { line: number; href: string }[] = [];
  const tasks: (Task & { line: number; section: string })[] = [];
  const diagnostics: Diagnostic[] = [];
  const sections: {
    title: string;
    line: number;
    start: number;
    end: number;
  }[] = [];
  const blocks: {
    line: number;
    sectionLine: number;
    start: number;
    end: number;
    indent: string;
    tasks: Task[];
  }[] = [];
  let section = "";

  const lineStarts = [
    0,
    ...Array.from(source.matchAll(/\n/gu), (match) => match.index + 1),
  ];
  function lineAt(offset: number): number {
    let start = 0;
    let end = lineStarts.length;
    while (start < end) {
      const middle = Math.floor((start + end) / 2);
      if ((lineStarts[middle] ?? Infinity) <= offset) start = middle + 1;
      else end = middle;
    }
    return start;
  }

  function visit(
    list: Token[],
    from: number,
    to: number,
    topLevel = false,
  ): void {
    let cursor = from;
    for (const [index, token] of list.entries()) {
      const found = source.indexOf(token.raw, cursor);
      const matched = found >= 0 && found + token.raw.length <= to;
      const offset = matched ? found : cursor;
      const line = lineAt(offset);
      if (token.type === "heading") {
        const title = headingText(token).trim();
        const base = title
          .toLowerCase()
          .replace(/[^\p{L}\p{N}\p{M}\p{Pc}\p{Cf} -]/gu, "")
          .replaceAll(" ", "-");
        let anchor = base;
        for (let suffix = 1; headingAnchors.has(anchor); suffix++) {
          anchor = `${base}-${suffix}`;
        }
        headingAnchors.add(anchor);
        anchors.add(anchor);
        if (topLevel) {
          section = title;
          const last = sections.at(-1);
          if (last) last.end = offset;
          sections.push({ title, line, start: offset, end: source.length });
        }
      }

      if (token.href !== undefined) links.push({ href: token.href, line });
      if (token.type === "html") {
        const html = load(token.raw, {}, false);
        for (const element of html("[id], a[name], a[href], img[src]")) {
          const node = html(element);
          for (const id of [
            node.attr("id"),
            node.is("a") ? node.attr("name") : undefined,
          ]) {
            if (id) anchors.add(id);
          }
          const href = node.is("a") ? node.attr("href") : node.attr("src");
          if (href !== undefined) links.push({ href, line });
        }
        if (
          isSpec &&
          token.block &&
          taskMarker.test(token.raw.split("\n", 1)[0] ?? "")
        ) {
          const block =
            topLevel && section
              ? readTaskBlock(token, list[index + 1])
              : {
                  errors: [
                    "Spec task block requires a preceding heading and top-level placement.",
                  ],
                };
          if ("errors" in block) {
            for (const message of block.errors)
              diagnostics.push({ line, message });
          } else {
            const code = list[index + 1];
            const heading = sections.at(-1);
            if (matched && code && heading) {
              const codeStart = offset + token.raw.length;
              const codeEnd = codeStart + code.raw.trimEnd().length;
              if (source.startsWith(code.raw, codeStart)) {
                blocks.push({
                  line,
                  sectionLine: heading.line,
                  start: source.indexOf("\n", codeStart) + 1,
                  end: source.lastIndexOf("\n", codeEnd - 1),
                  indent: /^ */u.exec(code.raw)?.[0] ?? "",
                  tasks: block.tasks,
                });
              }
            }
            for (const task of block.tasks) {
              if (
                task.status === "done" &&
                task.verification?.result !== "passed"
              ) {
                diagnostics.push({
                  line,
                  message: `Task ${JSON.stringify(task.id)} marked done requires a passing verification.`,
                });
              }
              if (task.verification?.report !== undefined) {
                links.push({ line, href: task.verification.report });
              }
              tasks.push({ ...task, line, section });
            }
          }
        }
      }

      const children = childTokenLists(token);
      for (const child of children)
        visit(child, offset, Math.min(to, offset + token.raw.length));
      if (matched) cursor = offset + token.raw.length;
    }
  }

  visit(tokens, 0, source.length, true);
  return { anchors, links, tasks, diagnostics, sections, blocks };
}

export async function checkMarkdownLinks(
  file: string,
  links: ReturnType<typeof inspectMarkdown>["links"],
  getTarget: (
    file: string,
    needsAnchors: boolean,
  ) => Promise<boolean | Set<string>>,
): Promise<Diagnostic[]> {
  const diagnostics: Diagnostic[] = [];
  for (const { href, line } of links) {
    if (/^(?:[a-z][a-z\d+.-]*:|\/\/)/iu.test(href)) continue;
    const [destination = "", fragment = ""] = href.split(/#(.*)/u);
    let target: string;
    let anchor: string;
    try {
      const filename = decodeURIComponent(destination.split("?")[0] ?? "");
      anchor = decodeURIComponent(fragment);
      target = filename
        ? path.posix.normalize(
            filename.startsWith("/")
              ? filename.slice(1)
              : path.posix.join(path.posix.dirname(file), filename),
          )
        : file;
    } catch {
      diagnostics.push({
        line,
        message: `Invalid URL encoding in link: ${href}`,
      });
      continue;
    }
    if (
      target === ".." ||
      target.startsWith("../") ||
      target.startsWith("/") ||
      /[\\:]/u.test(target) ||
      target.includes("\0")
    ) {
      diagnostics.push({
        line,
        message: `Link escapes the repository or uses an invalid path: ${href}`,
      });
      continue;
    }
    const exists = await getTarget(
      target,
      Boolean(anchor) && /\.(?:md|markdown)$/iu.test(target),
    );
    if (exists === false) {
      diagnostics.push({
        line,
        message: `Link target does not exist: ${href}`,
      });
    } else if (exists instanceof Set && !exists.has(anchor)) {
      diagnostics.push({
        line,
        message: `Markdown heading or anchor does not exist: ${href}`,
      });
    }
  }
  return diagnostics;
}
