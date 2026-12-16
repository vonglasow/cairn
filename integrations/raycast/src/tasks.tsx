import { Action, ActionPanel, Form, Icon, List, showToast, Toast, useNavigation } from "@raycast/api";
import { useEffect, useState } from "react";
import { cairn, Task, tasks } from "./cairn";

const COLUMNS = ["current", "todo"];

async function run(args: string[], said: string, then: () => void) {
  try {
    await cairn(args);
    await showToast({ style: Toast.Style.Success, title: said });
    then();
  } catch (e) {
    await showToast({ style: Toast.Style.Failure, title: "Refused", message: String(e) });
  }
}

function Ask(props: { task: Task; title: string; field: string; args: (value: string) => string[]; then: () => void }) {
  const { pop } = useNavigation();
  return (
    <Form
      navigationTitle={`#${props.task.number} ${props.task.title}`}
      actions={
        <ActionPanel>
          <Action.SubmitForm
            title={props.title}
            onSubmit={(v: { value: string }) => run(props.args(v.value), props.title, () => (props.then(), pop()))}
          />
        </ActionPanel>
      }
    >
      <Form.TextField id="value" title={props.field} />
    </Form>
  );
}

export default function Command() {
  const [board, setBoard] = useState<Record<string, Task[]>>({});
  const [loading, setLoading] = useState(true);
  const load = () => {
    setLoading(true);
    Promise.all(COLUMNS.map(tasks))
      .then((lists) => setBoard(Object.fromEntries(COLUMNS.map((c, i) => [c, lists[i]]))))
      .catch((e) => showToast({ style: Toast.Style.Failure, title: "cairn did not answer", message: String(e) }))
      .finally(() => setLoading(false));
  };
  useEffect(load, []);
  return (
    <List isLoading={loading} searchBarPlaceholder="Search the tasks">
      {COLUMNS.map((column) => (
        <List.Section key={column} title={column}>
          {(board[column] ?? []).map((t) => (
            <List.Item
              key={t.number}
              title={t.title}
              subtitle={`#${t.number}`}
              keywords={[String(t.number), ...t.labels]}
              accessories={[...t.labels.map((l) => ({ tag: l })), { text: t.priority }]}
              actions={
                <ActionPanel>
                  <Action title="Focus" icon={Icon.Eye} onAction={() => run(["task", "focus", String(t.number)], "In focus", load)} />
                  <Action
                    title="Done"
                    icon={Icon.CheckCircle}
                    onAction={() => run(["task", "edit", String(t.number), "--column", "done"], "Done", load)}
                  />
                  <Action
                    title="Done with Its Steps"
                    icon={Icon.CheckCircle}
                    onAction={() => run(["task", "edit", String(t.number), "--column", "done", "--yes"], "Done", load)}
                  />
                  <Action.Push
                    title="Add a Step"
                    icon={Icon.List}
                    target={<Ask task={t} title="Add the step" field="Step" args={(v) => ["step", "new", String(t.number), v]} then={load} />}
                  />
                  <Action.Push
                    title="Add Time"
                    icon={Icon.Clock}
                    target={<Ask task={t} title="Add the time" field="Time (1h30m)" args={(v) => ["timesheet", "add", String(t.number), v]} then={load} />}
                  />
                  <Action.CopyToClipboard title="Copy the Number" content={`#${t.number}`} />
                </ActionPanel>
              }
            />
          ))}
        </List.Section>
      ))}
    </List>
  );
}
