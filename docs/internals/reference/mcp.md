# Reference: mcp

`OpenGUITestMcp.exe`: the bridge between an agent of AI and Studio.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## main.rs

`OpenGUITestMcp.exe`: a bridge between an agent of AI, that speaks the Model Context Protocol by the standard input and output, and OpenGUITest Studio, that does everything.
It knows nothing of the suites nor of the tools: it asks Studio which ones there are, and takes each call to it.

## studio.rs

The real Studio: the one that is open or, when there is none, the one that is next to this program, that is opened.

- `struct Real`
