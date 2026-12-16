import { execFile } from "node:child_process";
import { getPreferenceValues } from "@raycast/api";

/** A task as `cairn task list --json` gives it. */
export interface Task {
  number: number;
  title: string;
  column: string;
  priority: string;
  labels: string[];
}

/** Runs cairn with --json and gives its answer; a refusal is thrown with its text. */
export function cairn<T>(args: string[]): Promise<T> {
  const { binary, workspace } = getPreferenceValues<{ binary: string; workspace: string }>();
  const all = workspace ? [...args, "--workspace", workspace, "--json"] : [...args, "--json"];
  return new Promise((resolve, reject) => {
    execFile(binary || "cairn", all, (failed, out) => {
      try {
        const answer = JSON.parse(out);
        if (answer.error) reject(new Error(answer.error));
        else resolve(answer as T);
      } catch {
        reject(failed ?? new Error(out));
      }
    });
  });
}

/** The tasks of one column, in the board's order. */
export async function tasks(column: string): Promise<Task[]> {
  const fields = ["number", "title", "column", "priority", "labels"].flatMap((f) => ["--fields", f]);
  const answer = await cairn<{ tasks: Task[] }>(["task", "list", "--filter", `column:${column}`, ...fields]);
  return answer.tasks;
}
