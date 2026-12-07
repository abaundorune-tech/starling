'use strict';

const fs = require('node:fs');
const path = require('node:path');
const core = require('@actions/core');
const { DefaultArtifactClient } = require('@actions/artifact');

async function main() {
  const abi = core.getInput('abi', { required: true });
  const root = path.join(process.env.GITHUB_WORKSPACE, 'target', 'android');
  const entries = fs.readdirSync(root);
  const apk = entries.filter((name) => name.startsWith('starling-preview-') && name.endsWith('.apk'));
  if (apk.length !== 1) throw new Error(`Expected one preview APK, found ${apk.length}`);
  const client = new DefaultArtifactClient();
  const upload = async (name, files) => {
    const result = await client.uploadArtifact(name, files.map((file) => path.join(root, file)), root, {
      retentionDays: 90,
      compressionLevel: 0,
    });
    core.info(`Uploaded ${name} (artifact ${result.id})`);
  };
  await upload(`starling-preview-${abi}`, apk);
  const symbols = entries.filter((name) => name.startsWith('lib') && name.endsWith('-symbols.so'));
  if (symbols.length) await upload(`starling-symbols-${abi}`, symbols);
}

main().catch((error) => core.setFailed(error.message));
