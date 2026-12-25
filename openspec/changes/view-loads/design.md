## Decisions

1. **An own hook, no library.** The need is one read, one error, a reload and a poll. The hook has about 130 lines with its comments. A library adds a cache that no view needs.
2. **The path is the identity of the data.** The hook compares the path of the answer with the path of the render, so the data of another path never shows, also not for one frame. `subject` changes this for a path with a parameter that does not change what the data belongs to.
3. **The next poll starts after the answer.** A timer without this rule gives a slow station more and more reads.
4. **`replace` ends the running read.** The answer of a command is newer than a read that started before it.
5. **A failed read keeps the shown data** and gives the error. A view that must not show old data tests the error.
