import { beforeEach, describe, expect, it } from "vitest";
import { desktop } from "./desktop";

describe("browser preview repository", () => {
  beforeEach(() => localStorage.clear());

  it("persists, renames, and deletes conversations", async () => {
    const created = await desktop.createConversation();
    await desktop.renameConversation(created.id, "Local test");
    expect((await desktop.listConversations()).find((item) => item.id === created.id)?.title).toBe("Local test");
    await desktop.deleteConversation(created.id);
    expect((await desktop.listConversations()).some((item) => item.id === created.id)).toBe(false);
  });
  it("keeps memory preferences and facts separate from conversations", async () => {
    expect((await desktop.memoryStatus()).enabled).toBe(false);
    await desktop.setMemorySettings(true, true);
    await desktop.addMemory("Atlas project");
    await desktop.addMemory("atlas project");
    expect(await desktop.memories()).toHaveLength(1);
    const fact = (await desktop.memories())[0];
    await desktop.updateMemory(fact.id, "Orion project");
    expect((await desktop.memories())[0].content).toBe("Orion project");
    await desktop.setMemorySettings(false, false);
    expect(await desktop.memories()).toHaveLength(1);
    await desktop.deleteMemory(fact.id);
    expect(await desktop.memories()).toHaveLength(0);
  });
  it("never simulates local embeddings in browser preview", async () => {
    await expect(desktop.indexMemories()).rejects.toThrow("desktop application");
    await expect(desktop.addMemory(" ")).rejects.toThrow("1–500");
  });
});
