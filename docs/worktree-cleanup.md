# Cleaning up several worktrees

Open the worktrees tab on a machine you own. Once sizes settle, Yori orders
repositories by total size and folders within each by size, largest first.
Removing a folder or refreshing sizes leaves the other rows in order.
New folders appear at the end of their group. Close and reopen the tab
to rank everything by size again.

Check any linked worktree or use the arrow keys and Space. **Ready**
filters to clean, merged, unlocked folders with no active terminals.
**Select ready** adds them to your existing selection. The count includes
hidden checks. **All** shows them again and **Clear** unchecks everything.
The total covers measured folders. Actual space freed can differ.

**Review cleanup** checks the selection against a fresh list. Check the
paths and branches before confirming. Escape cancels. Only Ready folders
can be removed together. Branches stay unless you check **Also delete
merged branches**. Yori skips active, locked, missing, unreadable or
changed worktrees.

**Review next** opens the usual single-folder confirmation for the first
remaining worktree with changes or unmerged commits. It's available in
the results and directly on the toolbar when only these folders are
checked. It switches to All and unchecks that folder. You can cancel or
remove it, then use **Review next** again for the next folder. Check
the changes listed in each dialog before confirming.

Yori asks the machine to remove each ready folder in turn. It never forces
a batch removal. The review reflects the last check. Other people or
programs can still change a folder afterwards. Git may refuse a removal
or keep a branch. Check the results for each item. A removal is confirmed
only after a later list shows the folder gone.

**Cleanup results** shows how many selected worktrees Yori confirmed
were removed and estimates the space freed from their last measured
sizes. If some sizes are unknown, the estimate covers only the measured
folders. Skipped folders and unverified removals never count toward it.

Closing the tab stops pending removals. A request already sent can finish.
After a disconnect, check the list again before retrying.
