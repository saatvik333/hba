// hba's tab group code. hba evaluates it in its extension's service worker with every call
// (`groups.rs`), so a worker the browser started from an older hba's files runs this version
// too. The DevTools protocol cannot group tabs; only the extension API can.
({
  /** Tab ids of DevTools page targets. `chrome.debugger.getTargets` maps them without attaching
   * to anything. */
  async tabIds(pageTargets) {
    const wanted = new Set(pageTargets);
    return (await chrome.debugger.getTargets())
      .filter((target) => wanted.has(target.id) && target.tabId !== undefined)
      .map((target) => target.tabId);
  },

  /** Moves the tabs of `pageTargets` into the group titled `title` in their window, creating it
   * where missing. Tabs already in a group stay there: the user put them there, or the browser
   * did, because their opener was in it. Returns how many tabs moved. */
  async group(pageTargets, title) {
    let moved = 0;
    for (const tabId of await this.tabIds(pageTargets)) {
      try {
        const tab = await chrome.tabs.get(tabId);
        if (tab.groupId !== chrome.tabGroups.TAB_GROUP_ID_NONE || tab.pinned) continue;
        // Popup and app windows have no tab groups.
        if ((await chrome.windows.get(tab.windowId)).type !== "normal") continue;
        const groups = await chrome.tabGroups.query({ windowId: tab.windowId });
        const existing = groups.find((candidate) => candidate.title === title);
        if (existing) {
          await chrome.tabs.group({ groupId: existing.id, tabIds: [tabId] });
        } else {
          const groupId = await chrome.tabs.group({ createProperties: { windowId: tab.windowId }, tabIds: [tabId] });
          try {
            await chrome.tabGroups.update(groupId, { title });
          } catch (error) {
            await chrome.tabs.ungroup([tabId]).catch(() => {});
            throw error;
          }
        }
        moved += 1;
      } catch {
        // Tab or window closed concurrently; continue grouping the remaining tabs.
      }
    }
    return moved;
  },

  /** Takes the tabs of `pageTargets` out of groups titled `title`; the browser deletes a group
   * when its last tab leaves, saved copy included. Tabs in other groups stay where the user put
   * them. Returns how many tabs left a group. */
  async ungroup(pageTargets, title) {
    const leaving = [];
    for (const tabId of await this.tabIds(pageTargets)) {
      try {
        const tab = await chrome.tabs.get(tabId);
        if (tab.groupId === chrome.tabGroups.TAB_GROUP_ID_NONE) continue;
        if ((await chrome.tabGroups.get(tab.groupId)).title === title) leaving.push(tabId);
      } catch {
        // Tab closed concurrently.
      }
    }
    if (leaving.length === 0) return 0;
    try {
      await chrome.tabs.ungroup(leaving);
      return leaving.length;
    } catch {
      let removed = 0;
      for (const tabId of leaving) {
        try {
          await chrome.tabs.ungroup([tabId]);
          removed += 1;
        } catch {}
      }
      return removed;
    }
  },

  /** Takes every tab but those of `heldPageTargets` out of groups titled `title`: tabs no
   * session holds, as in a group the browser restored after a restart. Returns how many left. */
  async sweep(heldPageTargets, title) {
    const held = new Set(await this.tabIds(heldPageTargets));
    const stale = [];
    for (const group of await chrome.tabGroups.query({ title })) {
      try {
        for (const tab of await chrome.tabs.query({ groupId: group.id })) {
          if (!held.has(tab.id)) stale.push(tab.id);
        }
      } catch {}
    }
    if (stale.length === 0) return 0;
    try {
      await chrome.tabs.ungroup(stale);
      return stale.length;
    } catch {
      let removed = 0;
      for (const tabId of stale) {
        try {
          await chrome.tabs.ungroup([tabId]);
          removed += 1;
        } catch {}
      }
      return removed;
    }
  },
})
