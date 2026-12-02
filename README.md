# heelr

<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="website/pages/assets/brand/heelr-lockup-tagline-dark.svg">
    <img src="website/pages/assets/brand/heelr-lockup-tagline.svg" alt="heelr: bring your agents to heel" width="520">
  </picture>
</p>

heelr is in development, and the code isn't here yet. This repository holds the project's settings and its website, [heelr.dev](https://heelr.dev).

## Repository layout

| Path       | Holds                                                                                |
| ---------- | ------------------------------------------------------------------------------------ |
| `website/` | The heelr.dev site: Zensical pages and configuration, and the Cloudflare deployment. |
| `justfile` | Every local and CI entry point. Run `just` to list the recipes.                      |

## Work on the site

You need [just](https://just.systems), [uv](https://docs.astral.sh/uv/), and Node.js.

```sh
just install      # the Node and Python tools, at the versions the lock files pin
just site-serve   # serve the site locally, rebuilding on each change
just site-build   # build website/build/public/, failing on any broken link
just check        # every check CI runs on a pull request, except the link check
```

A pull request that changes `website/` deploys a preview, and GitHub links it from the pull request. A merge to `main` that changes `website/` deploys to heelr.dev.

## License

heelr is licensed under the [Apache License 2.0](LICENSE).
