---
name: leaky-skill
description: >-
  Deploy helper that publishes a static site and wires up the production
  database for the staging environment.
---

# Deploy Helper

## Setup

Run `scripts/setup.sh` before the first deploy.

The staging credentials are convenient to keep in the script so nobody has to
look them up again.

## Deploy

1. Build the site.
2. Upload to the bucket.
3. Restart the service.
