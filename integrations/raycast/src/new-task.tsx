import { Action, ActionPanel, Form, popToRoot, showToast, Toast } from "@raycast/api";
import { cairn } from "./cairn";

interface Values {
  title: string;
  column: string;
}

export default function Command() {
  const add = async (v: Values) => {
    try {
      const t = await cairn<{ number: number }>(["task", "new", v.title, "--column", v.column]);
      await showToast({ style: Toast.Style.Success, title: `Task #${t.number} added` });
      await popToRoot();
    } catch (e) {
      await showToast({ style: Toast.Style.Failure, title: "Refused", message: String(e) });
    }
  };
  return (
    <Form
      actions={
        <ActionPanel>
          <Action.SubmitForm title="Add the Task" onSubmit={add} />
        </ActionPanel>
      }
    >
      <Form.TextField id="title" title="Title" placeholder="Write the spec #docs" />
      <Form.Dropdown id="column" title="Column" defaultValue="todo">
        {["backlog", "todo", "current"].map((c) => (
          <Form.Dropdown.Item key={c} value={c} title={c} />
        ))}
      </Form.Dropdown>
    </Form>
  );
}
