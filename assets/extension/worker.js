// hba sends its code with every call over DevTools (`src/extensions/groups.js` in hba), so a
// worker started from an older hba's files still runs the current code. This worker only has to
// exist: its global scope is where that code reaches the `tabs`, `tabGroups` and `debugger` APIs.
