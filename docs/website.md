# Website

The website is in `site/`. The workflow `.github/workflows/pages.yml` publishes it on GitHub Pages when a push to `main` changes that folder. The address is <https://dlhck.github.io/fax/>.

## Use fax.dlhck.com

1. At the DNS provider of `dlhck.com`, add a record: type `CNAME`, name `fax`, value `dlhck.github.io`. The value has no `/fax`. This record takes the place of the wildcard record of `dlhck.com` for this name.
2. In the repository, open **Settings › Pages**, write `fax.dlhck.com` in **Custom domain** and click **Save**.
3. When GitHub has the certificate, select **Enforce HTTPS**.

A `CNAME` file in the repository has no effect, because a workflow publishes the site. GitHub then redirects `dlhck.github.io/fax` to the new address. Change the address in `README.md` and `og:image` in `site/index.html`.
