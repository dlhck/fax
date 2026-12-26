# Website

The website is in `site/`. The workflow `.github/workflows/pages.yml` publishes it on GitHub Pages when a push to `main` changes that folder. The address is <https://fax.dlhck.com/>.

## The custom domain

- The DNS of `dlhck.com` has a record of type `CNAME` with the name `fax` and the value `dlhck.github.io`. The value has no `/fax`. This record takes the place of the wildcard record of `dlhck.com` for this name.
- **Settings › Pages** of the repository has `fax.dlhck.com` in **Custom domain**. GitHub makes the certificate and renews it. GitHub redirects `dlhck.github.io/fax` to this address.
- A `CNAME` file in the repository has no effect, because a workflow publishes the site.

To change the domain, change the record and the setting. Then change the address in `README.md`, in this file and in `og:image` in `site/index.html`.
