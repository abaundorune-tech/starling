'use strict';
const fs = require('node:fs');
const path = require('node:path');
const deps = path.join(process.env.GITHUB_WORKSPACE, '.github', 'actions', 'preview-upload', 'node_modules', '@actions');
const core = require(path.join(deps, 'core'));
const { DefaultArtifactClient } = require(path.join(deps, 'artifact'));
async function main() {
  const root = path.join(process.env.RUNNER_TEMP, 'apk-artifact');
  const names = ['starling-preview-multiaccount-EXPERIMENTAL-0.9.2.apk', 'SHA256SUMS.txt', 'READ-ME-EXPERIMENTAL.txt'];
  const files = names.map(name => path.join(root, name));
  for (const file of files) if (!fs.statSync(file).isFile()) throw new Error(`Missing ${file}`);
  const result = await new DefaultArtifactClient().uploadArtifact(
    'starling-preview-multiaccount-EXPERIMENTAL-0.9.2', files, root,
    {retentionDays: 30, compressionLevel: 0},
  );
  core.notice(`Experimental APK artifact ${result.id}`);
}
main().catch(error => core.setFailed(error.message));
