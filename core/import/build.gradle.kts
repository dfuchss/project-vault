plugins {
    alias(libs.plugins.kotlin.jvm)
}

kotlin {
    jvmToolchain(21)
}

dependencies {
    implementation(project(":core:model"))
    implementation(libs.pdfbox)
    testImplementation(libs.kotlin.test.junit)
    testImplementation(libs.kotlinx.serialization.json)
}

tasks.test {
    // Set WRITE_GOLDEN=true to regenerate fixtures/golden/import.json and fixtures/pdf (see GoldenExportTest).
    inputs.property("writeGolden", providers.environmentVariable("WRITE_GOLDEN").orElse("false"))
    testLogging {
        showStandardStreams = true
        events("passed", "skipped", "failed")
    }
}
