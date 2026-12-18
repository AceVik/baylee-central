Synthetic fixtures for the server tests and local previews; every name and number is made up.
`downloads.json` is the client's downloads per release as the download page shows them
(`central_web::data::Downloads`: per platform in `Platform::ALL`'s order, and "other"); deployed,
the server counts them from GitHub's release list.
`funding.json` is the donations' figures as the site shows them (`central_web::data::Funding`):
what is given a month through each platform, in euro cents and by how many, and what was
given once. Deployed, Baylee Central says these figures (`PublicFunding`); this file is the
fallback the site shows until Central has answered.
