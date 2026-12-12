#!/usr/bin/env python3
"""Apply the narrow resource-only export to an already prepared 0.9.2 tree."""
from pathlib import Path
import shutil
import sys

root = Path(sys.argv[1])
java = root / 'packaging/android/java/io/github/juanluci/starling'
provider = java / 'GameFolderProvider.java'
text = provider.read_text()

def replace_once(old, new):
    global text
    if text.count(old) != 1:
        raise SystemExit(f'provider shape changed: {old[:80]!r}')
    text = text.replace(old, new)

replace_once('''    private static final String[] ROOT_COLUMNS = {''','''    private static final String RESOURCE_EXPORT = "prepared-resources-export";
    private static final java.util.concurrent.atomic.AtomicBoolean EXPORTING = new java.util.concurrent.atomic.AtomicBoolean();
    private static final String[] ROOT_COLUMNS = {''')
replace_once('''        addRow(cursor, folder(), id);
        return cursor;''','''        if (RESOURCE_EXPORT.equals(id)) addExportRow(cursor);
        else addRow(cursor, folder(), id);
        return cursor;''')
replace_once('''        cursor.setNotificationUri(getContext().getContentResolver(),
                DocumentsContract.buildChildDocumentsUri(authority(), id));''','''        if (GameFolder.ROOT.equals(id) && PreparedResourcesZip.available(getContext().getFilesDir())) {
            addExportRow(cursor);
        }
        cursor.setNotificationUri(getContext().getContentResolver(),
                DocumentsContract.buildChildDocumentsUri(authority(), id));''')
replace_once('''    private void addRow(MatrixCursor cursor, GameFolder folder, String id)''','''    private void addExportRow(MatrixCursor cursor) throws FileNotFoundException {
        if (!PreparedResourcesZip.available(getContext().getFilesDir())) throw new FileNotFoundException(RESOURCE_EXPORT);
        MatrixCursor.RowBuilder row = cursor.newRow();
        row.add(Document.COLUMN_DOCUMENT_ID, RESOURCE_EXPORT);
        row.add(Document.COLUMN_DISPLAY_NAME, "prepared-resources.starling");
        row.add(Document.COLUMN_MIME_TYPE, "application/zip");
        row.add(Document.COLUMN_FLAGS, 0); // read-only, no rename or delete
        row.add(Document.COLUMN_SIZE, null); // streaming zip size is unknown
        row.add(Document.COLUMN_LAST_MODIFIED, null);
    }

    private void addRow(MatrixCursor cursor, GameFolder folder, String id)''')
replace_once('''        return folder().isChild(parent, child);''','''        if (RESOURCE_EXPORT.equals(child)) return GameFolder.ROOT.equals(parent);
        return folder().isChild(parent, child);''')
replace_once('''        return new DocumentsContract.Path(
                parent == null ? GameFolder.ROOT : null, folder().path(parent, child));''','''        if (RESOURCE_EXPORT.equals(child)) {
            if (parent != null && !GameFolder.ROOT.equals(parent)) throw new FileNotFoundException(child);
            return new DocumentsContract.Path(parent == null ? GameFolder.ROOT : null,
                    java.util.Arrays.asList(GameFolder.ROOT, RESOURCE_EXPORT));
        }
        return new DocumentsContract.Path(
                parent == null ? GameFolder.ROOT : null, folder().path(parent, child));''')
replace_once('''        File file = folder().file(id);
        // Before opening: a write mode would make a file that is not there.''','''        if (RESOURCE_EXPORT.equals(id)) {
            if (!"r".equals(mode) || !PreparedResourcesZip.available(getContext().getFilesDir())) {
                throw new FileNotFoundException(id);
            }
            if (!EXPORTING.compareAndSet(false, true)) throw new FileNotFoundException("Export already in progress");
            final ParcelFileDescriptor[] pipe;
            try {
                pipe = ParcelFileDescriptor.createReliablePipe();
            } catch (IOException e) {
                EXPORTING.set(false);
                throw failed(e);
            }
            final File privateFiles = getContext().getFilesDir();
            try {
                new Thread(() -> {
                    try {
                        PreparedResourcesZip.write(privateFiles, new ParcelFileDescriptor.AutoCloseOutputStream(pipe[1]));
                        pipe[1].close();
                    } catch (Exception e) {
                        try { pipe[1].closeWithError("Resource export failed"); } catch (IOException ignored) {}
                    } finally {
                        EXPORTING.set(false);
                    }
                }, "prepared-resource-export").start();
            } catch (RuntimeException e) {
                EXPORTING.set(false);
                try { pipe[0].close(); pipe[1].close(); } catch (IOException ignored) {}
                throw new FileNotFoundException("Cannot start resource export");
            }
            return pipe[0];
        }
        File file = folder().file(id);
        // Before opening: a write mode would make a file that is not there.''')
provider.write_text(text)
shutil.copyfile(Path(__file__).with_name('PreparedResourcesZip.java'), java / 'PreparedResourcesZip.java')
# Newer version code permits installing over both existing 0.9.1 and 0.9.2 Preview.
build = root / 'packaging/android/build_apk.py'
s = build.read_text()
assert s.count('VERSION_CODE = 16') == 1
build.write_text(s.replace('VERSION_CODE = 16', 'VERSION_CODE = 17'))
print('Applied resource-only read-only export to prepared Preview; versionCode 17')
