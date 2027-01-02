# Publiczne benchmarki języków

Dwa programy z benchmarków, w których porównuje się języki. Każdy robi to samo co jego odpowiedniki w innych językach. Wyniki są w [docs/performance.md](../../docs/performance.md#sowa-i-inne-języki), a powtarza je `tools/benchmarks/run.sh`.

- [leibniz/](leibniz/): liczy π ze wzoru Leibniza, z benchmarku [speed-comparison](https://github.com/niklas-heer/speed-comparison). To jedna pętla na liczbach `Float`, więc mierzy samo liczenie.
- [related_posts/](related_posts/): dla każdego wpisu znajduje pięć z największą liczbą wspólnych tagów, z benchmarku [related_post_gen](https://github.com/zupat/related_post_gen). Mierzy listy, słownik i pętle w pętli.

```
cd examples/benchmarks/leibniz
sowa build
.sowa/app_rs
```

`related_posts` czyta `posts.json` z bieżącego katalogu. Przykładowe dane daje `sowa run tools/benchmarks -- posts 5000`.
