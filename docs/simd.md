# The SIMD code of `iri-rs`

This page is for people who want to read, judge or change the SIMD code. It assumes that you know roughly what a vector, a mask and a byte shuffle are. If you don't, the [short version](../README.md#what-makes-it-fast) is a better start.

## What it is built for

Of 100,000 URLs from popular websites, 76% have no query, no fragment and no escape. 87% have at most 128 bytes, and 99% are already in their normal form. Most of the design follows from that.

- A parser usually goes from component to component. Each one ends at another place in each URL, and the CPU guesses many of these branches wrong. This one asks the same few questions about the whole text of every URL.
- Parsing keeps the text and returns only the places where the components end. So the kernels of the parser only read.
- Before `iri-rs` normalises, it looks for a reason to do the work, and for most text there is none. Before it compares two texts in detail, it checks whether they are the same.

## One lookup for the whole text

This section and the next two are about AVX2, SSSE3 and NEON. With SSE2 and in portable code, the parser does go from component to component.

The grammar has a set of characters for each component, and these sets lie inside each other. What a host name can hold, a path can hold too, and a query can hold all of that. So a byte that a path can hold is right in nearly every place.

Two tables of 16 bytes describe the set of the path, without the `%`. A byte `b` is looked up by its low and its high half.

```text
found = low[b & 15] & high[b >> 4]
```

The result is zero for a byte that isn't in the set. Three of its eight bits mark a `/`, a `:` and an `@`, so the same lookup finds these as well.

If no byte gives zero, there is no query, no fragment, no escape and no wrong character. In a web address, the first mark after `https://` is nearly always the `/` that ends the host, and then all ends are known. If it is a `:` or an `@`, there is a port or a user name, and masks of these bytes check it.

A text of 17 to 64 bytes needs no loop. It is read from its beginning and from its end, and the two parts may overlap. Longer text is tested 64 bytes at a time.

## Queries, fragments and escapes

If a byte gives zero, a second lookup follows, with the set of the query, the `#` and the `%`. It makes masks with one bit for each byte. If there is a `%`, a third lookup marks the hex digits. Text of up to 64 bytes starts with the second lookup, unless it begins with `https://`, `http://`, `file://` or `urn:`. It is usually a relative link, and many of those have a `?` or a `#`.

These are the masks for a short URL. The first byte is the lowest bit, so `>>` moves a mark to the left in this picture.

```text
text  http://a/b%2f?q#f
%     ..........1......
?     .............1...
#     ...............1.
hex   .......1.1.11...1
```

The first `?` or `#` ends the path, and the first `#` ends the query. A second `#` is a mistake. Two hex digits have to follow every `%`, and one step checks that for all of them.

```text
wrong = percent & !(hex >> 1 & hex >> 2)
```

In longer text, an escape can start in one block of 64 bytes and end in the next. Two bits carry over what has to follow.

An IPv6 address is checked in the same way. Masks of the `:` and the hex digits show whether there are eight groups, or up to seven and one `::`, and whether a group is longer than four digits.

The first mistake is the lowest wrong bit. A few unusual texts go to [the scanner](../src/scan.rs) instead, a plain parser that follows the grammar step by step.

## Characters beyond ASCII

An IRI can hold nearly every character beyond ASCII, but not all. For the letters of most languages, the first byte in UTF-8 is enough to know, because the bytes C3 to ED only start characters that are allowed. Others need more, such as emoji and private-use characters.

For those, in text of more than 16 bytes, more lookups test every byte together with the next one. They find the pairs that stand in a character that may be wrong. Only if there is one is the text decoded, one character at a time.

## Resolving and normalising

These work 16 bytes at a time and need nothing beyond SSE2 or NEON, with one exception.

Resolving copies the beginning of the base and then the link. Each `../` at the start of the link is taken off the base first, so what it removes is never copied. That works unless the path of the base has a `.` or `..` itself. While it copies, `iri-rs` looks for a `/` with a `.` after it. If the base has a host, the link has no scheme of its own and there is no such pair, the copy is the result.

A URN goes to `urn-rs`. For everything else, normalising starts with one pass over the text, with four questions. Is there a `%` anywhere, a `/` before a `.`, an upper-case letter before the path, or an `@`, a `%` or a `[` there? The answers are collected in vectors and read once at the end.

If there is a `%`, and the scheme and the host are in their normal form, the exception comes in. A lookup for each of the two digits tells whether the escape stands for a character that needs none, and a comparison finds lower-case digits. This needs a byte shuffle. AVX2 tests 32 bytes at a time, SSSE3 and NEON 16, and with SSE2 the escapes are checked one by one.

## Instruction sets

| Target | Kernels | Vector |
|---|---|--:|
| x86-64 | AVX2, with BMI1, BMI2, LZCNT and POPCNT | 32&nbsp;bytes |
| x86-64 | SSSE3 | 16&nbsp;bytes |
| x86-64 | SSE2, one component at a time | 16&nbsp;bytes |
| AArch64, little-endian | NEON | 16&nbsp;bytes |

On x86-64 with `std`, the CPU is asked once and the answer is kept in an atomic. Without `std`, the features of the build decide. Every other target runs [portable code](../src/scan/kernels/scalar.rs), and so does x86-64 without SSE2 or AArch64 without NEON. `iri!` runs the scanner too, when your program is compiled. With `RUSTFLAGS="--cfg iri_rs_scalar"`, `iri-rs` has only the portable code. The crates that it depends on don't change.

SSE2 has no byte shuffle, so it can't look anything up. There the scanner goes through the components, and compares 16 bytes at a time with the ranges of characters that end one.

The [scan of a whole text](../src/scan/kernels/simd/whole.rs) is written once, as a macro. AVX2, SSSE3 and NEON each have a module with the functions that it needs, such as the lookup and the masks.

## Why the `unsafe` code is sound

- Outside the tests, only [one module](../src/scan/kernels/simd/dispatch.rs) calls the kernels of the parser, and each call names the check that allows it.
- The scan loads vectors without a bounds check. A function that does so takes a type that proves how long the text is, tests the length, or computes the place from it. A test puts texts next to memory that can't be read. With checks, real URLs took 3% to 6% longer on the M3 Max.
- Accessors such as `path()` cut the text without testing the ends again. They do that only for the string types of the standard library, because another type could return a different text each time. The tests and the fuzzing compare the ends that every kernel finds with those of the scanner.
- Resolving and normalising write through pointers into a `String` that has the room. They write the text as it is, or with ASCII in place of ASCII, so it stays valid UTF-8. Miri runs these writes and the loads of the scan with SSSE3 and AVX2. It can't run the NEON code.

## What didn't work

- Making the masks right away for text over 128 bytes, without the lookup for the path before them. On the M3 Max, text with a `?`, `#` or `%` gained 10%, but all other text took twice as long.
- Asking whether a link of up to 64 bytes has any `?`, `#` or `%` before making their masks. About half of the generated links that I tested have one, so the CPU guessed that branch wrong and lost more than the masks cost.
- Putting the first two lookups into one function. With NEON, it has to save registers on the stack, and every URL pays for that.
- A loop of its own for comparing two equal texts on x86-64. The `memcmp` of glibc compares 32 bytes at a time and was faster. On AArch64 the loop stayed, for up to 128 bytes.
