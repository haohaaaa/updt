import assert from "node:assert/strict";
import { mkdtempDisposable, readFile, writeFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import path from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";
import { execa } from "execa";
import {
  checkMarkdownLinks,
  inspectMarkdown,
  normalizeMarkdown,
} from "./docs-markdown.ts";
import type {
  TaskEditInspection,
  TaskEditPlan,
  TaskEditRequest,
  TaskOperation,
} from "./spec-task-edit.ts";

const marker = "<!-- spec-tasks -->";
const fence = "```";
const task = {
  id: "config.overwrite-preview",
  title: "核对覆盖预览",
  status: "pending_verification",
};
const failedVerification = {
  kind: "automated",
  result: "failed",
  command: "pnpm test --filter preview",
  verifiedAt: "2026-12-03",
};
const passedAutomatedVerification = {
  kind: "automated",
  result: "passed",
  command: "pnpm test --filter preview",
  verifiedAt: "2026-12-04",
  report: "reports/preview.md",
};
const passedManualVerification = {
  kind: "manual",
  result: "passed",
  verifiedBy: "bimer",
  note: "已核对交互预览",
  verifiedAt: "2026-12-04",
};

function taskBlock(json: string): string {
  return [marker, `${fence}json`, json, fence].join("\n");
}

test("reads a task under the nearest heading while ignoring the same marker in an example", () => {
  const block = taskBlock(JSON.stringify({ tasks: [task] }));
  const source = [
    "# 规格",
    "",
    "````markdown",
    block,
    "````",
    "",
    "## 导入",
    "",
    block,
  ].join("\r\n");
  const { tasks, diagnostics } = inspectMarkdown(source, true);
  assert.deepEqual(diagnostics, []);
  assert.deepEqual(tasks, [{ ...task, section: "导入", line: 12 }]);
  assert.deepEqual(inspectMarkdown(source, false).tasks, []);
});

test("reports invalid task syntax, schema violations, and unverifiable completion", () => {
  const done = { ...task, status: "done" };
  for (const [source, diagnostic] of [
    [taskBlock("{"), /invalid JSON/u],
    [taskBlock('{"tasks":[]}'), /tasks/u],
    [
      taskBlock(JSON.stringify({ tasks: [{ ...task, title: "  " }] })),
      /tasks\.0\.title/u,
    ],
    [
      taskBlock(JSON.stringify({ tasks: [{ ...task, status: "started" }] })),
      /tasks\.0\.status/u,
    ],
    [
      taskBlock(JSON.stringify({ tasks: [{ ...task, id: "has spaces" }] })),
      /tasks\.0\.id/u,
    ],
    [taskBlock(JSON.stringify({ tasks: [{ ...task, extra: 1 }] })), /extra/u],
    [
      taskBlock(
        JSON.stringify({
          tasks: [
            {
              ...task,
              verification: { ...passedAutomatedVerification, command: " " },
            },
          ],
        }),
      ),
      /tasks\.0\.verification/u,
    ],
    [
      taskBlock(
        JSON.stringify({
          tasks: [
            {
              ...task,
              verification: { ...passedManualVerification, verifiedBy: " " },
            },
          ],
        }),
      ),
      /tasks\.0\.verification/u,
    ],
    [
      taskBlock(
        JSON.stringify({
          tasks: [
            {
              ...task,
              verification: {
                ...passedAutomatedVerification,
                verifiedAt: "2026/12/04",
              },
            },
          ],
        }),
      ),
      /tasks\.0\.verification/u,
    ],
    [taskBlock(JSON.stringify({ tasks: [done] })), /passing verification/u],
    [
      taskBlock(
        JSON.stringify({
          tasks: [
            {
              ...done,
              verification: failedVerification,
            },
          ],
        }),
      ),
      /passing verification/u,
    ],
    [taskBlock("{}").slice(0, -fence.length), /closed JSON fence/u],
    [
      taskBlock("{}").replace(`${marker}\n`, `${marker}\n\n`),
      /immediately after/u,
    ],
  ] as const) {
    const { diagnostics } = inspectMarkdown(`# Spec\n\n${source}`, true);
    assert.equal(diagnostics[0]?.line, 3);
    assert.match(diagnostics[0]?.message ?? "", diagnostic);
  }
  assert.match(
    inspectMarkdown(taskBlock("{}"), true).diagnostics[0]?.message ?? "",
    /preceding heading/u,
  );
});

test("checks local and reference links against decoded and deduplicated heading anchors", async () => {
  const target = inspectMarkdown(
    '## 中文 `CLI`\n\n## 中文 CLI\n\n<a id="explicit-anchor"></a>\n',
    false,
  );
  assert.deepEqual(
    [...target.anchors],
    ["中文-cli", "中文-cli-1", "explicit-anchor"],
  );
  const source = [
    "[标题](../guide.md#%E4%B8%AD%E6%96%87-cli)",
    "[重复][duplicate]",
    "[显式锚点](../guide.md#explicit-anchor)",
    "[丢失标题](../guide.md#missing)",
    "[丢失文件](absent.md)",
    "[外部](https://example.com/missing.md)",
    "",
    "[duplicate]: ../guide.md#中文-cli-1",
    "",
    "```md",
    "[示例](ignored.md)",
    "```",
  ].join("\n");
  const { links } = inspectMarkdown(source, false);
  const diagnostics = await checkMarkdownLinks(
    "docs/meta/source.md",
    links,
    async (file, needsAnchors) => {
      assert.equal(needsAnchors, file === "docs/guide.md");
      return needsAnchors ? target.anchors : false;
    },
  );
  assert.deepEqual(diagnostics, [
    {
      line: 4,
      message: "Markdown heading or anchor does not exist: ../guide.md#missing",
    },
    { line: 5, message: "Link target does not exist: absent.md" },
  ]);
});

test("queries open tasks and verification records from specification files", async () => {
  await using repo = await mkdtempDisposable(
    path.join(tmpdir(), "docs-check-"),
  );
  const file = "example-SPEC.md";
  const filename = path.join(repo.path, file);
  const runner = fileURLToPath(new URL("./docs.ts", import.meta.url));
  await execa("git", ["init", "--quiet"], { cwd: repo.path });
  const spec = (tasks: object[]) =>
    `# Example\n\n## Import\n\n${taskBlock(JSON.stringify({ tasks }))}`;
  const todoTask = { id: "config.repair", title: "Implement", status: "todo" };
  const pendingTask = { ...task, verification: failedVerification };
  await writeFile(filename, spec([pendingTask, todoTask]));
  const run = (...args: string[]) =>
    execa(process.execPath, [runner, ...args], {
      cwd: repo.path,
      reject: false,
    });

  const query = async (...args: string[]) => {
    const result = await run("tasks", ...args);
    assert.equal(result.exitCode, 0, result.stderr);
    return JSON.parse(result.stdout) as unknown;
  };
  assert.deepEqual(await query(), [
    { file, ...task, section: "Import", line: 5 },
    { file, ...todoTask, section: "Import", line: 5 },
  ]);
  assert.deepEqual(await query("--status", "pending_verification"), [
    { file, ...pendingTask, section: "Import", line: 5 },
  ]);
  assert.deepEqual(await query("--status", "todo"), [
    { file, ...todoTask, section: "Import", line: 5 },
  ]);
  assert.deepEqual(await query("--kind", "automated"), [
    { file, ...pendingTask, section: "Import", line: 5 },
  ]);
  assert.deepEqual(await query("--all"), [
    { file, ...pendingTask, section: "Import", line: 5 },
    { file, ...todoTask, section: "Import", line: 5 },
  ]);
  assert.equal((await run("tasks", "--all", "--status", "todo")).exitCode, 1);

  const done = {
    ...task,
    status: "done",
    verification: passedAutomatedVerification,
  };
  await writeFile(filename, spec([done]));
  const missingReport = await run("check");
  assert.equal(missingReport.exitCode, 1);
  assert.equal(
    missingReport.stderr,
    `${file}:5: Link target does not exist: reports/preview.md`,
  );

  const reportDir = path.join(repo.path, "reports");
  await import("node:fs/promises").then(({ mkdir }) =>
    mkdir(reportDir, { recursive: true }),
  );
  await writeFile(path.join(reportDir, "preview.md"), "# Preview Report\n");
  const result = await run("check");
  assert.equal(result.exitCode, 0, result.stderr);
  assert.deepEqual(await query(), []);
  const record = { file, ...done, section: "Import", line: 5 };
  assert.deepEqual(await query("--id", task.id), [record]);
  assert.deepEqual(await query("--all"), [record]);
  assert.deepEqual(await query("--status", "done"), [record]);
  assert.deepEqual(await query("--kind", "manual"), []);
  assert.deepEqual(await query("--id", todoTask.id), []);
  assert.equal((await run("tasks", "--status", "unknown")).exitCode, 1);
  assert.equal((await run("tasks", "--kind", "unknown")).exitCode, 1);

  const manualDone = {
    ...task,
    status: "done",
    verification: passedManualVerification,
  };
  await writeFile(filename, spec([manualDone]));
  assert.equal((await run("check")).exitCode, 0);
  assert.deepEqual(await query("--kind", "manual"), [
    { file, ...manualDone, section: "Import", line: 5 },
  ]);

  const otherFile = "other-SPEC.md";
  const otherFilename = path.join(repo.path, otherFile);
  await writeFile(otherFilename, spec([done]));
  const duplicate = await run("check");
  assert.equal(duplicate.exitCode, 1);
  assert.equal(
    duplicate.stderr,
    `${otherFile}:5: Duplicate task ID "${task.id}" (first declared at ${file}:5).`,
  );
  assert.equal((await run("tasks", "--id", task.id)).exitCode, 1);

  await writeFile(
    otherFilename,
    `# Example\n\n${taskBlock(JSON.stringify({ tasks: [{ ...todoTask, status: "done" }] }))}`,
  );
  const invalidDone = await run("check");
  assert.equal(invalidDone.exitCode, 1);
  assert.equal(
    invalidDone.stderr,
    `${otherFile}:3: Task "${todoTask.id}" marked done requires a passing verification.`,
  );
  const partial = await run("tasks", "--all");
  assert.equal(partial.exitCode, 1);
  assert.ok(partial.stderr.includes("requires a passing verification."));
  assert.deepEqual(
    (JSON.parse(partial.stdout) as { id: string }[]).map(({ id }) => id),
    [task.id, todoTask.id],
  );

  await writeFile(otherFilename, "# Example\n\n[Broken](missing.md)\n");
  const broken = await run("check");
  assert.equal(broken.exitCode, 1);
  assert.equal(
    broken.stderr,
    `${otherFile}:3: Link target does not exist: missing.md`,
  );
  const structured = await run("check", "--json");
  assert.equal(structured.exitCode, 1);
  assert.equal(structured.stderr, "");
  assert.deepEqual(JSON.parse(structured.stdout), {
    checkedDocuments: 2,
    diagnostics: [
      {
        file: otherFile,
        line: 3,
        message: "Link target does not exist: missing.md",
      },
    ],
  });
  await writeFile(otherFilename, "# Example\n");
  const clean = await run("check", "--json");
  assert.equal(clean.exitCode, 0);
  assert.deepEqual(JSON.parse(clean.stdout), {
    checkedDocuments: 2,
    diagnostics: [],
  });
});
test("prepares local SPEC task edits without changing the saved document", async () => {
  await using repo = await mkdtempDisposable(path.join(tmpdir(), "docs-edit-"));
  await execa("git", ["init", "--quiet"], { cwd: repo.path });
  const file = "fixture-SPEC.md";
  const filename = path.join(repo.path, file);
  const remoteBlock = taskBlock(
    JSON.stringify({
      tasks: [{ id: "fixture.existing", title: "Existing", status: "todo" }],
    }),
  );
  const original = `# Fixture\n\n## Section\n\nFirst section.  \n\n## Section\n\n${remoteBlock}\nTail.\n`;
  const write = (content: string) =>
    writeFile(filename, content.replaceAll("\n", "\r\n"));
  await write(original);
  const runner = fileURLToPath(new URL("./docs.ts", import.meta.url));
  const run = (request: TaskEditRequest) =>
    execa(process.execPath, [runner, "task-edit"], {
      cwd: repo.path,
      input: JSON.stringify(request),
      reject: false,
    });
  async function inspect() {
    const result = await run({ action: "inspect", file });
    assert.equal(result.exitCode, 0, result.stderr);
    return JSON.parse(result.stdout) as TaskEditInspection;
  }
  async function prepare(operation: TaskOperation, revision?: string) {
    return run({
      action: "prepare",
      file,
      operation,
      revision: revision ?? (await inspect()).revision,
    });
  }
  async function apply(operation: TaskOperation) {
    const previous = await readFile(filename, "utf8");
    const result = await prepare(operation);
    assert.equal(result.exitCode, 0, result.stderr);
    assert.equal(await readFile(filename, "utf8"), previous);
    const edit = JSON.parse(result.stdout) as TaskEditPlan;
    const source = normalizeMarkdown(previous);
    const next =
      source.slice(0, edit.start) + edit.text + source.slice(edit.end);
    await write(next);
    return { edit, next };
  }
  const initial = await inspect();
  const [, first, second] = initial.sections;
  assert.ok(first && second);
  assert.equal(first.title, second.title);
  assert.notEqual(first.line, second.line);
  const create = {
    kind: "create",
    id: "fixture.new",
    title: "New task",
    sectionLine: first.line,
  } as const;
  const inserted = await apply(create);
  assert.match(inserted.next, /First section\. {2}\n\n<!-- spec-tasks -->/u);
  assert.equal(inserted.edit.start, inserted.edit.end);
  assert.ok(inserted.next.endsWith(`${remoteBlock}\nTail.\n`));
  assert.equal(
    (await readFile(filename, "utf8")).replaceAll("\r\n", "").includes("\n"),
    false,
  );
  assert.match(
    (await prepare(create, initial.revision)).stderr,
    /操作期间已修改/u,
  );

  const afterInsert = await inspect();
  const targetSection = afterInsert.sections.at(-1);
  assert.ok(targetSection?.blocks[0]);
  const append = await apply({
    ...create,
    id: "fixture.append",
    sectionLine: targetSection.line,
    blockLine: targetSection.blocks[0],
  });
  assert.equal(
    append.next.slice(0, append.edit.start),
    inserted.next.slice(0, append.edit.start),
  );
  assert.ok(append.next.endsWith("\n```\nTail.\n"));
  assert.equal(inspectMarkdown(append.next, true).tasks.length, 3);

  await writeFile(
    path.join(repo.path, "other-SPEC.md"),
    `# Other\n\n${remoteBlock}\n`,
  );
  assert.match(
    (await prepare({ ...create, id: "fixture.existing" })).stderr,
    /ID 已存在或重复/u,
  );
  await apply({ kind: "ready", id: create.id });
  const record = {
    kind: "automated",
    result: "passed",
    verifiedAt: "2026-12-05",
    command: "pnpm test",
    report: "./report.md#result",
  } as const;
  const verify = {
    kind: "verify",
    id: create.id,
    record,
    returnToTodo: false,
  } as const;
  assert.match((await prepare(verify)).stderr, /target does not exist/u);
  await writeFile(path.join(repo.path, "report.md"), "# Result\n");
  await apply(verify);
  const reopened = await apply({ kind: "reopen", id: create.id });
  const latest = inspectMarkdown(reopened.next, true).tasks.find(
    (task) => task.id === create.id,
  );
  assert.equal(latest?.status, "pending_verification");
  assert.deepEqual(latest?.verification, record);
  await write(`# Fixture\n\n## Invalid\n\n${taskBlock("{broken}")}\n`);
  const invalid = (await inspect()).sections.at(-1);
  assert.ok(invalid);
  assert.match(
    (await prepare({ ...create, sectionLine: invalid.line })).stderr,
    /invalid JSON/u,
  );
});
