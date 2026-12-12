package io.github.juanluci.starling;

import java.io.ByteArrayInputStream;
import java.io.ByteArrayOutputStream;
import java.io.File;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.util.HashSet;
import java.util.Set;
import java.util.zip.ZipEntry;
import java.util.zip.ZipInputStream;

/** Synthetic files only: no game data, accounts or network. */
public final class PreparedResourcesZipTest {
    private static void check(boolean ok, String message) { if (!ok) throw new AssertionError(message); }
    public static void main(String[] args) throws Exception {
        Path temp = Files.createTempDirectory("resource-export-test");
        Path privateDir = Files.createDirectory(temp.resolve("private"));
        Path resources = Files.createDirectory(privateDir.resolve("resources"));
        Files.createDirectories(privateDir.resolve("accounts"));
        Files.write(privateDir.resolve("accounts/secret"), "synthetic-secret".getBytes(StandardCharsets.UTF_8));
        Files.write(resources.resolve("sunrise-resources.json"), "{\"data_version\":1}".getBytes(StandardCharsets.UTF_8));
        Files.createDirectories(resources.resolve("assets/minecraft"));
        Files.write(resources.resolve("assets/minecraft/example"), new byte[] {1,2,3});
        check(PreparedResourcesZip.available(privateDir.toFile()), "manifest available");
        ByteArrayOutputStream bytes = new ByteArrayOutputStream();
        PreparedResourcesZip.write(privateDir.toFile(), bytes);
        Set<String> names = new HashSet<>();
        String last = "";
        try (ZipInputStream zip = new ZipInputStream(new ByteArrayInputStream(bytes.toByteArray()))) {
            ZipEntry entry;
            byte[] buffer = new byte[128];
            while ((entry = zip.getNextEntry()) != null) {
                names.add(entry.getName());
                last = entry.getName();
                while (zip.read(buffer) != -1) { /* exercise CRC */ }
            }
        }
        check(names.size() == 2 && names.contains("assets/minecraft/example"), "only resources");
        check(names.contains("sunrise-resources.json") && last.equals("sunrise-resources.json"), "manifest last");
        Files.createSymbolicLink(resources.resolve("link"), privateDir.resolve("accounts/secret"));
        try {
            PreparedResourcesZip.write(privateDir.toFile(), new ByteArrayOutputStream());
            throw new AssertionError("symbolic link was exported");
        } catch (IOException expected) { /* fail closed */ }
        Files.delete(resources.resolve("link"));
        Files.delete(resources.resolve("sunrise-resources.json"));
        check(!PreparedResourcesZip.available(privateDir.toFile()), "missing manifest");
        System.out.println("Synthetic resources: ZIP, private-data isolation, symlink rejection and missing manifest passed");
    }
}
