#!/usr/bin/env node

/**
 * Verify that en.json and fr.json have the exact same i18n keys.
 * Fails with exit code 1 if any key is missing in either file.
 */

import { readFileSync } from "fs";
import { resolve, dirname } from "path";
import { fileURLToPath } from "url";

const __dirname = dirname(fileURLToPath(import.meta.url));
const root = resolve(__dirname, "..");

const enPath = resolve(root, "src/i18n/en.json");
const frPath = resolve(root, "src/i18n/fr.json");

const en = JSON.parse(readFileSync(enPath, "utf-8"));
const fr = JSON.parse(readFileSync(frPath, "utf-8"));

function flattenKeys(obj, prefix = "") {
  const keys = [];
  for (const [key, value] of Object.entries(obj)) {
    const full = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "object" && value !== null && !Array.isArray(value)) {
      keys.push(...flattenKeys(value, full));
    } else {
      keys.push(full);
    }
  }
  return keys;
}

const enKeys = new Set(flattenKeys(en));
const frKeys = new Set(flattenKeys(fr));

let errors = 0;

for (const key of enKeys) {
  if (!frKeys.has(key)) {
    console.error(`MISSING in fr.json: ${key}`);
    errors++;
  }
}

for (const key of frKeys) {
  if (!enKeys.has(key)) {
    console.error(`MISSING in en.json: ${key}`);
    errors++;
  }
}

if (errors > 0) {
  console.error(`\ni18n check FAILED: ${errors} missing key(s)`);
  process.exit(1);
} else {
  console.log(`i18n check OK: ${enKeys.size} keys in sync`);
}
