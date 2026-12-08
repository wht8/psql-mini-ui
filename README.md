# psql-mini-ui

> **Unofficial fork. Not affiliated with or endorsed by the DBFlux project.**
>
> This repository is a temporary, personal hard fork of
> [DBFlux](https://github.com/0xErwin1/dbflux) by Ignacio Perez. It is not the
> official DBFlux, it publishes no releases or installers, and bugs found here
> must not be reported to the upstream project. For the real product, use
> [the upstream repository](https://github.com/0xErwin1/dbflux) and
> [dbflux.dev](https://dbflux.dev).

## What this fork does

The fork removes most of DBFlux to make a small client for personal use:

- Database drivers: only PostgreSQL and SQLite. All other drivers are removed.
- UI language: only English. The other translation catalogs are removed.
- Other features are removed when they are not needed.

The trimming is in progress. Until it is done, the source tree can still
contain upstream code, documentation, and names.

## Name and trademark

"DBFlux", the DBFlux logo, and `dbflux.dev` are marks of the DBFlux project.
They are not covered by the code license. See [TRADEMARK.md](TRADEMARK.md).

- The DBFlux name stays in source files, commit history, and documentation
  only to show where the code comes from. The upstream trademark policy
  permits this.
- This repository does not publish builds. Before any build is published, the
  display name, window title, bundle identifier, and icons must be changed so
  that the build does not present itself as DBFlux.

## License

The code is licensed under either of the following licenses, at your option,
the same as upstream:

- [MIT](LICENSE-MIT)
- [Apache-2.0](LICENSE-APACHE)

Copyright for the original code belongs to the DBFlux authors. The full upstream
history is kept in this repository.
