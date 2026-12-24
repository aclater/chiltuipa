type: Fixed
The cursor now sits on the selected row in lists, so a screen reader follows Up and Down on the album list (#99); it is also a visible cursor in terminals that show one. `j`, `k` and Down at the end of a list are still not spoken. A test with ratatui's test backend checks where the cursor is.
