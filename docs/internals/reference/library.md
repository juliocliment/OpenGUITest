# Reference: library

`library32.exe`: where the libraries of 32 bits of the scripts are loaded, and what the runner does for those of 64.

Made from the comments of the code by `formats/tests/reference.rs`: it is not changed by hand. Only what a file offers to the others.

## host.rs

The other side of `DLL`: it loads the libraries and calls them, in a program of its own, so that one that fails does not take the run with it. The same code goes in `library32.exe` and,
for those of 64 bits, in the runner. The questions and the answers go through the standard input and output, each one with its length before.

- `const READY: [u8; 8]`: What it says when it is ready. What there may be before does not count.
- `const LOAD: u8`: What is asked for: a library by its path, a function by its name, a call, and what a routine of the script has given while a call waits for it.
- `const FIND: u8`
- `const CALL: u8`
- `const RETURN: u8`
- `const ANSWER: u8`: What comes first in what it says: whether it is the answer, or a function that is under way calls a routine of the script.
- `const CALLS: u8`
- `const NUMBER: u8`: The arguments of a call: a number, a place of a block, a text that is only for this call, a structure that goes whole, a text of OLE, a variant, where one of these or a number is, and a routine of the script.
- `const PLACE: u8`
- `const TEXT: u8`
- `const WHOLE: u8`
- `const OLE_TEXT: u8`
- `const VARIANT: u8`
- `const REFERENCE: u8`
- `const ROUTINE: u8`
- `const NOTHING: u8`: What a function gives.
- `const INTEGER: u8`
- `const SINGLE: u8`
- `const DOUBLE: u8`
- `const WIDE: u8`
- `const NARROW: u8`
- `const OF_OLE: u8`
- `const ANY: u8`
- `const FOUR: u8`: What a routine of the script takes: what fits in four bytes, in eight, a number with decimals of each size, a text, and a structure by its place.
- `const EIGHT: u8`
- `const FEW_DECIMALS: u8`
- `const DECIMALS: u8`
- `const WIDE_TEXT: u8`
- `const NARROW_TEXT: u8`
- `const RECORD: u8`
- `const OWN_TEXT: u8`: What there is in a pointer of a block: a text of its own, a place of another block, or a number that is a text for whoever reads it.
- `const LINK: u8`
- `const OTHER_TEXT: u8`
- `const MOST: usize`: How many things a function may take. The ones that it does not take do no harm in 64 bits: who calls cleans up.
- `fn end(code: u32) -> !`
- `struct Reader<'a>(pub &'a [u8])`

**`Reader<'a>`**

- `fn u8(&mut self) -> u8`
- `fn u32(&mut self) -> u32`
- `fn u64(&mut self) -> u64`
- `fn bytes(&mut self) -> &'a [u8]`

**In the file**

- `struct Writer(pub Vec<u8>)`

**`Writer`**

- `fn u8(&mut self, n: u8)`
- `fn u32(&mut self, n: u32)`
- `fn u64(&mut self, n: u64)`
- `fn bytes(&mut self, b: &[u8])`

**In the file**

- `fn text_at(p: usize, wide: bool) -> Vec<u8>`: The text that there is somewhere, without its zero.
- `struct Variant`: A `VARIANT`: what it is, and from its byte 8 what it has, that in 64 bits may take 16.

**`Variant`**

- `fn new() -> Variant`

**In the file**

- `unsafe fn say_variant(p: *const Variant, w: &mut Writer)`: Writes a variant. An object, or a list of several dimensions, is only for the program that has it: then it says what it is.  # Safety It has to be a `VARIANT`.
- `fn hear_variant(r: &mut Reader, to: &mut Variant) -> Result<(), u16>`: Reads one in the place of another that has nothing. The error is what it was, when it could not come.
- `type Does = unsafe fn(*const c_void, u32, &[u64]) -> u64`: Who does what a routine says: with its number and what it is given, and it says what it gives.
- `struct Hook`: Something that a library calls as a function, and that is done by somebody else.

**`Hook`**

- `fn new(who: *const c_void, does: Does, number: u32, count: u32, decimals: u8) -> Option<alloc::boxed::Box<Hook>>`: It has to stay where it is while a library may call it.

**In the file**

- `unsafe fn enter(at: *const c_void, words: &[u64; MOST], decimals: [bool; 4], gives: u8) -> (u64, f64)`: Calls a function: what it gives as a whole number and with decimals.  # Safety It has to take that.
- `fn serve() -> !`: Until the runner closes its side.
- `fn attend(from: usize, to: usize) -> bool`: Hears and answers in some files until the other side closes them. Whether it could begin.

## main.rs

`library32.exe`: where the libraries of 32 bits that a script uses are loaded, because a program of 64, as the runner, cannot. The runner opens it and asks it for each call; it has no
window. Those of 64 bits go in the same way, in another `OpenGUITestRunner.exe`. As the agent, without standard library or C runtime.

