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
- A build of this fork presents itself as **PSQL Mini UI**: the window title,
  the executable (`psql-mini-ui.exe`), its version resource, the application
  id and the icon all use that name. The icon is a new design, not derived
  from the DBFlux logo. The DBFlux logo files are removed.
- Internal names that a user does not see are unchanged: the crate names, the
  data directory, `dbflux.db` and the keyring service name. Keeping them lets
  an existing setup keep its connections and settings.
- This repository does not publish builds.

## License

The code is licensed under either of the following licenses, at your option,
the same as upstream:

- [MIT](LICENSE-MIT)
- [Apache-2.0](LICENSE-APACHE)

Copyright for the original code belongs to the DBFlux authors. The full upstream
history is kept in this repository.
