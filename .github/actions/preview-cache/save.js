'use strict';

const cache = require('../preview-upload/node_modules/@actions/cache');
const core = require('../preview-upload/node_modules/@actions/core');
const path = require('node:path');

const root = process.env.GITHUB_WORKSPACE;
const cargo = process.env.CARGO_HOME || path.join(process.env.HOME, '.cargo');
// No APK output, signing files, tokens, ~/.cargo credentials or runner temporary directory.
const paths = [path.join(cargo, 'registry'), path.join(cargo, 'git'),
  path.join(root, 'target', 'quick'), path.join(root, 'target', 'aarch64-linux-android')];

async function main() {
  const key = core.getState('cacheKey');
  if (!key || key === core.getState('cacheMatched')) return;
  try {
    const id = await cache.saveCache(paths, key);
    core.info(`Saved build cache ${id}`);
  } catch (error) {
    core.warning(`Cache save failed: ${error.message}`);
  }
}
main().catch((error) => core.warning(`Cache save failed: ${error.message}`));
