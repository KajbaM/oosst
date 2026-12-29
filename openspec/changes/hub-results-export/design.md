# Design

## The print of the browser, not a PDF writer

The session report has its own PDF writer, because it draws targets at true size. The result list is one table for each event. The print of the browser breaks it into pages, repeats the header row, and writes a PDF file on each system.

## The same rows as the page

The files have the rows that the user sees. A second selection for the file would let the paper differ from the screen.

## One CSV with both scores

The file has the integer and the decimal totals. `ranked_by` tells which scores decide the place. The series totals are in one cell, because the number of series is different for each session mode.
