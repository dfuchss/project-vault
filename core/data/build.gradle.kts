plugins {
    alias(libs.plugins.kotlin.jvm)
    alias(libs.plugins.sqldelight)
}

kotlin {
    jvmToolchain(21)
}

sqldelight {
    databases {
        create("VaultDatabase") {
            packageName.set("org.fuchss.projectvault.data.db")
        }
    }
}

dependencies {
    implementation(project(":core:model"))
    implementation(libs.sqldelight.runtime)
    implementation(libs.sqldelight.sqlite.driver)
    testImplementation(libs.kotlin.test.junit)
}

tasks.test {
    // WRITE_GOLDEN=true regenerates fixtures/vault (see GoldenExportTest); VAULT_EXCHANGE_DIR is for VaultExchangeTest.
    inputs.property("writeGolden", providers.environmentVariable("WRITE_GOLDEN").orElse("false"))
    inputs.property("vaultExchangeDir", providers.environmentVariable("VAULT_EXCHANGE_DIR").orElse(""))
}
