package org.fuchss.projectvault.imports

import kotlinx.serialization.json.JsonObject
import org.fuchss.projectvault.imports.ReferenceJson.obj
import org.fuchss.projectvault.imports.ReferenceJson.str
import org.junit.Assume.assumeTrue
import java.io.File
import java.security.MessageDigest
import java.util.logging.LogManager
import kotlin.test.Test

/**
 * Writes what this module reads from real statements, for `scripts/statement-parity.sh`.
 *
 * The files are private. Nothing about them may be printed, not even in an exception: the output
 * folder is a temporary one that the script deletes, and its files are numbered by the order of
 * the content hashes.
 */
class ParityDumpTest {

    @Test
    fun `dump the parsed samples`() {
        val samples = System.getenv("PROJECT_VAULT_SAMPLES")
        val output = System.getenv("PROJECT_VAULT_PARITY_DIR")
        assumeTrue("only for scripts/statement-parity.sh", samples != null && output != null)
        LogManager.getLogManager().reset() // PDFBox logs font names
        val isWritten = runCatching {
            sampleFiles(File(samples!!)).forEachIndexed { index, file ->
                File(output!!, "$index.json").writeText(dump(file).toString())
            }
        }.isSuccess
        check(isWritten) { "the dump failed" }
    }

    private fun sampleFiles(folder: File): List<File> =
        folder.listFiles { file -> file.isFile && file.extension.lowercase() in setOf("pdf", "csv") }!!
            .sortedBy { sha256(it.readBytes()) }

    private fun sha256(bytes: ByteArray) =
        MessageDigest.getInstance("SHA-256").digest(bytes).joinToString("") { "%02x".format(it) }

    private fun dump(file: File): JsonObject =
        runCatching { ReferenceJson.parsed(file) }.getOrElse { obj("error" to str("unreadable")) }
}
