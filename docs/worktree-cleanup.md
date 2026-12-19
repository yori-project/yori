# Cleaning up several worktrees

Open the worktrees tab from a machine you own. **Ready** shows clean
worktrees with no commits missing from the default branch. Locked or
missing folders and worktrees with terminals working there stay out of
the selection. **All** restores the full list. Use **Clean up** on a
single row for exceptions, with the usual [individual review](client.md).

Check individual rows or choose **Select ready**. The arrow keys move
between rows and Space toggles a ready row. The total describes
the measured folders. Actual space freed can differ. **Review cleanup**
checks the selection against a new list. Check the paths and branches
before confirming. Escape cancels the review. A changed or unavailable
item is skipped. Branches stay unless you check **Also delete merged branches**.

Yori asks the machine to remove each folder in turn. It never forces
a batch removal. The review reflects the last check. Other people or
programs can still change a folder afterwards. Git may refuse a removal
or keep a branch. Check the results for each item. A removal is confirmed
only after a later list shows the folder gone.

Closing the tab stops pending removals. A request already sent can finish.
After a disconnect, check the list again before retrying.
