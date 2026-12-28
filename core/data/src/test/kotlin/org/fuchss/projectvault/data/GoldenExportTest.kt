package org.fuchss.projectvault.data

import org.junit.Assume.assumeTrue
import java.io.File
import java.nio.file.Files
import java.sql.Connection
import java.sql.DriverManager
import kotlin.test.Test

/**
 * Writes a synthetic vault as SQL text, the reference the Rust port is tested against (vault files
 * themselves are never committed). Run:
 * `WRITE_GOLDEN=true ./gradlew :core:data:test --tests '*GoldenExportTest*'`.
 */
class GoldenExportTest {

    @Test
    fun `write the synthetic vault as SQL`() {
        assumeTrue("set WRITE_GOLDEN=true to regenerate", System.getenv("WRITE_GOLDEN") == "true")
        val file = File(Files.createTempDirectory("pvault-golden").toFile(), "v.pvault")
        SyntheticVault.write(file)
        val sql = DriverManager.getConnection("jdbc:sqlite:${file.absolutePath}").use(::dump)
        File("../../fixtures/vault/kotlin-vault.sql").apply { parentFile.mkdirs() }.writeText(sql)
    }

    private fun dump(connection: Connection): String {
        val schema = connection.strings("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY rowid")
        val tables = connection.strings("SELECT name FROM sqlite_master WHERE type = 'table' ORDER BY rowid")
        return (schema.map { "$it;" } + tables.flatMap { rows(connection, it) }).joinToString("\n", postfix = "\n")
    }

    private fun rows(connection: Connection, table: String): List<String> {
        val columns = connection.strings("SELECT name FROM pragma_table_info('$table')")
        val values = columns.joinToString(" || ', ' || ") { "quote(\"$it\")" }
        return connection.strings("SELECT $values FROM $table ORDER BY rowid")
            .map { "INSERT INTO $table(${columns.joinToString()}) VALUES ($it);" }
    }

    private fun Connection.strings(query: String): List<String> = createStatement().use { statement ->
        statement.executeQuery(query).use { rows -> generateSequence { if (rows.next()) rows.getString(1) else null }.toList() }
    }
}
