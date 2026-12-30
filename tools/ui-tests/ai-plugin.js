// AI setup offers use stubbed app commands and never change real agent settings.
const { chromium, start, calls, settle, check, done } = require("./lib.js");
(async () => {
  const b = await chromium.launch();
  const { page, errors } = await start(b);
  page.setDefaultTimeout(2500);
  const card = page.locator("#prompts .prompt");
  const visit = async (url, priv = false) => {
    await page.evaluate(([url, priv]) => {
      Object.assign(__state.tabs[0], { url, private: priv });
      __emit("tabs", __answers.snapshot());
    }, [url, priv]);
    await settle(page);
  };
  await visit("https://chatgpt.com.example.org/");
  await visit("https://claude.ai/", true);
  check(!await card.count(), "no private or lookalike offers");
  await visit("https://claude.ai/new");
  await card.getByText("Download Seek.mcpb").click();
  check((await calls(page, "open_url")).at(-1).input.endsWith("/download/Seek.mcpb"), "Claude download");
  await visit("https://claude.ai/chat");
  check(!await card.count(), "does not repeat");
  await page.evaluate(() => {
    __answers.agents_status = () => [{ id: "codex", installed: true }];
    __answers.agent_connect = () => "Restart Codex";
  });
  await visit("https://chatgpt.com/");
  await visit("https://example.org/");
  check(!await card.count(), "hidden after navigation");
  await visit("https://chatgpt.com/");
  await card.getByText("Connect Codex").click();
  check(!(await calls(page, "agent_connect")).length, "waits for consent");
  await page.locator("dialog[open]").getByRole("button", { name: "Connect", exact: true }).click();
  await settle(page);
  check((await calls(page, "agent_connect"))[0]?.id === "codex" && !await card.count(), "connects Codex");
  check(!errors.length, errors.join());
  const { page: panel, errors: panelErrors } = await start(b, { area: [8, 54, 1264, 738], settings: { folded: true, askedClaudePlugin: true } });
  panel.setDefaultTimeout(2500);
  const open = (url) => panel.evaluate((url) => __emit("ai-chat-open", url), url);
  await open("https://claude.ai/new");
  check(!await panel.locator("#ask-bar .prompt").count(), "Claude opt-out");
  await open("https://chatgpt.com/");
  await settle(panel);
  const bar = panel.locator("#ask-bar");
  check(await bar.getByText("Get Codex").isVisible(), "folded panel offers Codex");
  await bar.getByText("Don't ask again").click();
  await settle(panel);
  check((await calls(panel, "set_settings")).some(c => c.patch.askedChatgptPlugin), "independent opt-out");
  check(!panelErrors.length, panelErrors.join());
  const connected = await start(b, { settings: { claudeControl: true } });
  await connected.page.evaluate(() => {
    __answers.agents_status = () => [{ id: "codex", installed: true, connected: true }];
    __emit("ai-chat-open", "https://chatgpt.com/");
  });
  await settle(connected.page);
  check(!await connected.page.locator("#prompts .prompt").count(), "already connected");
  await b.close();
  done();
})().catch(e => { console.error(e); process.exit(1); });
