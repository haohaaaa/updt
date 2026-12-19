import { text } from "node:stream/consumers";
import { parseArgs } from "node:util";
import config from "../docs-check.config.json" with { type: "json" };
import {
  openTaskStatuses,
  taskStatuses,
  verificationKinds,
} from "./docs-markdown.ts";
import {
  isManagedDocument,
  isSpec,
  listMarkdown,
  scanDocs,
} from "./docs-scan.ts";
import { editSpecTask } from "./spec-task-edit.ts";

async function main() {
  const { positionals, values } = parseArgs({
    allowPositionals: true,
    options: {
      all: { type: "boolean" },
      status: { type: "string" },
      id: { type: "string" },
      kind: { type: "string" },
      json: { type: "boolean" },
    },
  });
  const [command] = positionals;
  const { all, id, json, kind, status } = values;
  const hasFilters =
    id !== undefined || kind !== undefined || status !== undefined;
  if (
    positionals.length !== 1 ||
    (command !== "check" && command !== "tasks" && command !== "task-edit") ||
    (command === "task-edit" && (all || hasFilters || json)) ||
    (command === "check" && (all || hasFilters)) ||
    (command === "tasks" && (json || (all && hasFilters))) ||
    (status !== undefined && !taskStatuses.includes(status)) ||
    (kind !== undefined &&
      !verificationKinds.includes(kind as (typeof verificationKinds)[number]))
  ) {
    throw new Error(
      `Usage: docs check [--json] | docs tasks [--all | [--status ${taskStatuses.join("|")}] [--id <id>] [--kind ${verificationKinds.join("|")}]]`,
    );
  }

  const folder = process.cwd();
  const files = (await listMarkdown(folder)).filter(
    command === "check" ? (file) => isManagedDocument(file, config) : isSpec,
  );
  if (command === "task-edit") {
    console.log(
      JSON.stringify(
        await editSpecTask(
          folder,
          JSON.parse(await text(process.stdin)),
          files,
        ),
      ),
    );
    return;
  }
  const {
    checkedDocuments,
    diagnostics: issues,
    tasks,
  } = await scanDocs(folder, files, command === "check");
  if (issues.length > 0) {
    process.exitCode = 1;
  }
  if (command === "check" && json) {
    console.log(
      JSON.stringify({ checkedDocuments, diagnostics: issues }, null, 2),
    );
    return;
  }
  for (const { file, line, message } of issues) {
    console.error(`${file}:${line}: ${message}`);
  }
  if (command === "check") {
    if (issues.length === 0) {
      console.log(
        `Checked ${checkedDocuments} Markdown documents (including link targets).`,
      );
    }
  } else if (issues.length === 0 || all) {
    const matches = tasks
      .filter((task) => {
        if (id !== undefined && task.id !== id) return false;
        if (kind !== undefined && task.verification?.kind !== kind)
          return false;
        if (status !== undefined) return task.status === status;
        return all || hasFilters || openTaskStatuses.includes(task.status);
      })
      .map(({ verification, ...task }) =>
        (all || hasFilters) && verification ? { ...task, verification } : task,
      );
    console.log(JSON.stringify(matches, null, 2));
  }
}

await main().catch((error: unknown) => {
  console.error(error instanceof Error ? error.message : String(error));
  process.exitCode = 1;
});
