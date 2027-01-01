# Example project: hello

The simplest program in Sowa, the same one as on [sowalang.org](https://sowalang.org/#example). It asks for a name and prints a greeting.

```
$ sowa run examples/hello
What's your name? Martha
Hello, Martha!
```

- [src/main.sowa](src/main.sowa): the spec. The function `greet` gets a name as a parameter, and `example` says what text it must return.
- [docs/greeting.md](docs/greeting.md): the description. The line `doc greeting.md#wording` in the spec points to it, and `{greet}` in the description points back to the function. `sowa check` checks both links, and `sowa test` runs the example from the description.
- [impl/main.impl.sowa](impl/main.impl.sowa): the code. A human doesn’t have to read it, because `sowa test` checks it against the `example`.
- [tests/main.test.sowa](tests/main.test.sowa): more tests. `run_main(input: "Martha\n")` runs the whole program and checks what it printed.
- [sowa.toml](sowa.toml): the project’s settings. It lists no files, servers or databases, so the program can’t reach any.

To check it:

```sh
sowa check examples/hello
sowa test examples/hello
```
