import assert from "node:assert/strict";
import { once } from "node:events";
import { test } from "node:test";
import { app } from "./app.ts";

test("agent logs in, opens a ticket and sees it in the list", async () => {
  const server = app.listen(0);
  await once(server, "listening");
  const base = `http://127.0.0.1:${server.address().port}/api/v1`;
  const json = { "content-type": "application/json" };
  try {
    const login = await fetch(`${base}/login`, {
      method: "POST",
      headers: json,
      body: JSON.stringify({ username: "agent", password: "agent-pass" }),
    });
    assert.equal(login.status, 200);
    const { token } = await login.json();
    const auth = { ...json, authorization: `Bearer ${token}` };

    const created = await fetch(`${base}/tickets`, {
      method: "POST",
      headers: auth,
      body: JSON.stringify({ title: "Printer on fire", description: "Floor 2", priority: "normal" }),
    });
    assert.equal(created.status, 201);

    const list = await fetch(`${base}/tickets`, { headers: auth });
    const tickets = await list.json();
    assert.deepEqual(
      tickets.map((ticket) => ticket.title),
      ["Printer on fire"],
    );
  } finally {
    server.closeAllConnections();
    server.close();
  }
});
