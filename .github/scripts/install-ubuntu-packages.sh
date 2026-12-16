#!/usr/bin/env bash
# Hosted Ubuntu CI needs distribution packages only. Keep signature checks
# and the runner's selected Ubuntu mirror without querying unrelated feeds.
set -euo pipefail
source_list=/etc/apt/sources.list.d/ubuntu.sources
if [[ ! -s "$source_list" ]]; then
    source_list=/etc/apt/sources.list
fi
test -s "$source_list"
options=(-o "Dir::Etc::sourcelist=$source_list" -o Dir::Etc::sourceparts=-)
sudo apt-get "${options[@]}" update
sudo apt-get "${options[@]}" install -y --no-install-recommends "$@"
