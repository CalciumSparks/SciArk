import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

android {
    namespace = "com.sciark.android"
    compileSdk = 35

    defaultConfig {
        applicationId = "com.sciark.android"
        minSdk = 26
        targetSdk = 35
        versionCode = 35
        versionName = "1.1.0"
        // 0.29 Phase 6：真机/模拟器仪器化验收入口。
        // 运行：./gradlew connectedDebugAndroidTest（需要已连接的设备/模拟器与 androidTest 依赖）。
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }

    // M5.1：发布签名信息只从环境变量读取；四个变量缺一不可，缺任何一个 release
    // 保持未签名（签名文件与口令不进入仓库）。
    val releaseKeystorePath = System.getenv("SCIARK_KEYSTORE_PATH")?.trim().orEmpty()
    val releaseKeystorePassword = System.getenv("SCIARK_KEYSTORE_PASSWORD")?.trim().orEmpty()
    val releaseKeyAlias = System.getenv("SCIARK_KEY_ALIAS")?.trim().orEmpty()
    val releaseKeyPassword = System.getenv("SCIARK_KEY_PASSWORD")?.trim().orEmpty()
    val releaseSigningReady = listOf(
        releaseKeystorePath,
        releaseKeystorePassword,
        releaseKeyAlias,
        releaseKeyPassword,
    ).all { it.isNotEmpty() }

    signingConfigs {
        if (releaseSigningReady) {
            create("release") {
                storeFile = file(releaseKeystorePath)
                storePassword = releaseKeystorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // 未配置上面的环境变量时这里为 null，assembleRelease 仍是未签名构建。
            signingConfig = signingConfigs.findByName("release")
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro",
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    buildFeatures {
        compose = true
        // M4.3：局域网公告里的版本号取 BuildConfig.VERSION_NAME。
        buildConfig = true
    }

    packaging {
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    implementation(project(":shared"))

    // Compose BOM keeps all Compose artifacts on one tested version set.
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)

    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.lifecycle:lifecycle-runtime-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-ktx:2.8.7")
    implementation("androidx.lifecycle:lifecycle-viewmodel-compose:2.8.7")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.9.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.7.3")

    implementation("androidx.compose.foundation:foundation")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.ui:ui-tooling-preview")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-core")

    testImplementation("junit:junit:4.13.2")

    // 0.29 Phase 6：仪器化验收（src/androidTest/java，默认目录），只由 connectedAndroidTest 使用。
    androidTestImplementation(composeBom)
    androidTestImplementation("androidx.test.ext:junit:1.2.1")
    androidTestImplementation("androidx.test:runner:1.6.2")
    androidTestImplementation("androidx.test:rules:1.6.1")
    androidTestImplementation("androidx.compose.ui:ui-test-junit4")

    debugImplementation("androidx.compose.ui:ui-tooling")
    // 0.29 Phase 6：ui-test-manifest 只为 androidTest 的 createComposeRule 提供宿主 Activity。
    // 离线构建（testDebugUnitTest/assembleRelease --offline）时不解析它，避免 debugRuntimeClasspath
    // 因缺少缓存的测试清单依赖而失败；联网时（connectedDebugAndroidTest）自动启用。
    if (!gradle.startParameter.isOffline) {
        debugImplementation("androidx.compose.ui:ui-test-manifest")
    }
}

// ── 0.29 Phase 6：发布签名配置核验（只读，不改变上面的签名逻辑）──────────────────────
// 输出状态到 build/reports/signing-config.txt，只写状态与缺失的变量名，绝不打印密钥值。
// 规则与 app/src/main/java/com/sciark/android/data/SigningConfigRules.kt 保持一致。
abstract class VerifyReleaseSigningConfigTask : DefaultTask() {
    @get:Input
    abstract val configured: Property<Boolean>

    @get:Input
    abstract val missingKeys: ListProperty<String>

    @get:OutputFile
    abstract val reportFile: RegularFileProperty

    @TaskAction
    fun writeReport() {
        val isConfigured = configured.get()
        val status = if (isConfigured) "signed-release-configured" else "unsigned-release-default"
        val missing = missingKeys.get().joinToString(",")
        val report = buildString {
            appendLine("status=$status")
            appendLine("configured=$isConfigured")
            append("missing=$missing")
        }
        reportFile.get().asFile.apply {
            parentFile.mkdirs()
            writeText(report)
        }
        logger.lifecycle("release signing status: $status" + if (missing.isEmpty()) "" else " (missing: $missing)")
    }
}

tasks.register<VerifyReleaseSigningConfigTask>("verifyReleaseSigningConfig") {
    val signingKeys = listOf(
        "SCIARK_KEYSTORE_PATH",
        "SCIARK_KEYSTORE_PASSWORD",
        "SCIARK_KEY_ALIAS",
        "SCIARK_KEY_PASSWORD",
    )
    val missing = signingKeys.filter { System.getenv(it)?.trim().isNullOrEmpty() }
    configured.set(missing.isEmpty())
    missingKeys.set(missing)
    reportFile.set(layout.buildDirectory.file("reports/signing-config.txt"))
    description = "Reports whether release signing env vars are configured without printing secrets"
    group = "verification"
}
