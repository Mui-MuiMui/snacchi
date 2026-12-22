plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.plugin.compose")
    id("org.jetbrains.kotlin.plugin.serialization")
}

// サイトに注入するアダプタ。Windows 版と同じものを使うので、先に `pnpm --filter @snacchi/adapters build` で作る
val adapters = rootDir.resolve("../adapters/dist")

android {
    namespace = "app.snacchi"
    compileSdk {
        version = release(37) { minorApiLevel = 2 }
    }

    defaultConfig {
        applicationId = "app.snacchi"
        minSdk = 31 // AVIF を OS だけで読める最初の版
        targetSdk = 37
        versionCode = 1
        versionName = "0.1.0"
    }
    buildTypes {
        release {
            // 自分の端末に入れるだけなので、デバッグ用の鍵で署名する。配布するときは専用の鍵に変える
            signingConfig = signingConfigs.getByName("debug")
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

tasks.named("preBuild") {
    val dir = adapters
    doFirst {
        for (site in listOf("x", "pommu", "chiact")) {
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
    testImplementation("junit:junit:4.13.2")
}
