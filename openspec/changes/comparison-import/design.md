## Decisions

- **One file, not a list of files.** A new import replaces the file before it. The user can put more results in one file.
- **The library keeps the file.** Each browser of the station then has the same results, and a backup contains them.
- **An imported result replaces the built-in result with the same id.** Thus the newest file of the project corrects a record that is not up to date.
- **A link instead of a download by OOSST.** A download by the station or by the page breaks A14 and NFR-SEC-002. It needs a decision of the project owner. A link needs one more step of the user and no exception.
- **Groups in the list.** A file can have many results for one discipline. The list shows the records first and then one group for each year, the newest one first.
- **Limits:** 5000 results, 1000 scores for each result, 120 characters for a name, and the request limit of 2 MiB (NFR-SEC-003).
