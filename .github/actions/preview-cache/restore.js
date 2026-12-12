'use strict';

const cache = require('../preview-upload/node_modules/@actions/cache');
const core = require('../preview-upload/node_modules/@actions/core');
const path = require('node:path');

const root = process.env.GITHUB_WORKSPACE;
const cargo = process.env.CARGO_HOME || path.join(process.env.HOME, '.cargo');
const paths = [path.join(cargo, 'registry'), path.join(cargo, 'git'),
  path.join(root, 'target', 'quick'), path.join(root, 'target', 'aarch64-linux-android')];
const prefix = 'starling-preview-android-arm64-v1-';
const key = prefix + process.env.GITHUB_SHA;

async function main() {
  try {
    const matched = await cache.restoreCache(paths, key, [prefix]);
    core.info(matched ? `Restored build cache ${matched}` : 'No build cache yet');
    core.saveState('cacheKey', key);
    core.saveState('cacheMatched', matched || '');
  } catch (error) {
    core.warning(`Cache restore failed: ${error.message}`);
    core.saveState('cacheKey', key);
  }
}
main().catch((error) => core.warning(`Cache restore failed: ${error.message}`));
