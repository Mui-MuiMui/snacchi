import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

// サイトに注入するアダプタ。Windows 版と同じものを使うので、先に `pnpm --filter @snacchi/adapters build` で作る
val adapters = rootDir.resolve("../adapters/dist")

// バージョンは Windows 版と同じ Cargo.toml の値を使う
val appVersion = Regex("""(?m)^version = "(\d+)\.(\d+)\.(\d+)"""")
    .find(rootDir.resolve("../desktop/src-tauri/Cargo.toml").readText())
    ?.destructured
    ?: error("Cargo.toml の version を x.y.z の形で読めません")

// 配布用の鍵（docs/release.md）。CI は環境変数で、手元は android/local.properties で渡す
val local = Properties().apply {
    rootDir.resolve("local.properties").takeIf { it.exists() }?.reader()?.use(::load)
}
val releaseKeystore: String? = System.getenv("SNACCHI_KEYSTORE") ?: local.getProperty("snacchi.keystore")
val releaseKeystorePassword: String? =
    System.getenv("SNACCHI_KEYSTORE_PASSWORD") ?: local.getProperty("snacchi.keystore.password")

android {
    namespace = "app.snacchi"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "app.snacchi"
        minSdk = 31 // AVIF を OS だけで読める最初の版
        targetSdk = 37
        val (major, minor, patch) = appVersion
        versionCode = major.toInt() * 1_000_000 + minor.toInt() * 1_000 + patch.toInt()
        versionName = "$major.$minor.$patch"
    }
    signingConfigs {
        if (releaseKeystore != null) {
            create("release") {
                storeFile = file(releaseKeystore)
                storePassword = releaseKeystorePassword
                keyAlias = "snacchi"
                keyPassword = releaseKeystorePassword
            }
        }
    }
    buildTypes {
        debug {
            // 更新の動作確認で、GitHub の代わりに使うサーバー（docs/release.md）
            buildConfigField("String", "UPDATE_ORIGIN", "\"${providers.gradleProperty("snacchi.updateOrigin").getOrElse("")}\"")
        }
        release {
            buildConfigField("String", "UPDATE_ORIGIN", "\"\"")
            // 配布用の鍵を渡していない PC では、デバッグ用の鍵で署名する。CI は署名を確かめてから配る
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    sourceSets["main"].assets.directories.add(adapters.path)
}

// テストが読む、モジュールの外のファイル。書いておかないと、これだけを変えたときにテストが飛ばされる
tasks.withType<Test>().configureEach {
    inputs.dir(rootDir.resolve("../adapters/fixtures"))
    inputs.file(rootDir.resolve("../design/tokens.json"))
}

tasks.named("preBuild") {
    val dir = adapters
    doFirst {
        for (site in listOf("x", "bluesky", "pommu", "chiact", "mixi2", "crepu", "misskey_io", "threads", "web")) {
            check(dir.resolve("$site.js").exists()) {
                "$site.js がありません。先に `pnpm --filter @snacchi/adapters build` を実行してください"
            }
        }
    }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2026.12.00"))
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.13.1")
    implementation("androidx.webkit:webkit:1.18.0")
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0")
    // QR コードの読み取り。カメラの画像を端末の外に出さず、Google Play 開発者サービスのない端末でも動く
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
    testImplementation("junit:junit:4.13.2")
}
