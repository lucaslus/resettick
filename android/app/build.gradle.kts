import groovy.json.JsonSlurper
import java.util.Properties

plugins {
    id("com.android.application")
}

val workspace = rootDir.resolve("..")
val abis = providers.gradleProperty("resettick.abis").get().split(',').map(String::trim).filter(String::isNotEmpty)
val minimumSdk = 26

// Locate CPUI's Java classes (CpuiActivity, CpuiInputView, CpuiInputConnection) from Cargo metadata.
val cpuiJava = providers.exec {
    workingDir = workspace
    commandLine("cargo", "metadata", "--format-version", "1")
}.standardOutput.asText.get().let { metadata ->
    @Suppress("UNCHECKED_CAST")
    val packages = (JsonSlurper().parseText(metadata) as Map<String, Any>)["packages"] as List<Map<String, Any>>
    val manifest = packages.first { it["name"] == "cpui" }["manifest_path"] as String
    File(manifest).resolveSibling("android/java")
}

val rustLibraries = layout.buildDirectory.dir("rust").get().asFile

val keystore = rootDir.resolve("keystore.properties").takeIf(File::exists)?.let { file ->
    Properties().apply { file.inputStream().use { load(it) } }
}

android {
    namespace = "io.github.lucaslus.resettick"
    compileSdk = 36
    ndkVersion = "28.2.13676358"

    defaultConfig {
        applicationId = "io.github.lucaslus.resettick"
        minSdk = minimumSdk
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        ndk {
            abiFilters += abis
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    sourceSets {
        getByName("main") {
            java.srcDir(cpuiJava)
            jniLibs.srcDir(rustLibraries)
        }
    }

    signingConfigs {
        keystore?.let { properties ->
            create("release") {
                storeFile = rootDir.resolve(properties.getProperty("storeFile"))
                storePassword = properties.getProperty("storePassword")
                keyAlias = properties.getProperty("keyAlias")
                keyPassword = properties.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.findByName("release")
        }
    }
}

fun abiToRustTarget(abi: String): Triple<String, String, String> = when (abi) {
    "arm64-v8a" -> Triple("aarch64-linux-android", "aarch64-linux-android${minimumSdk}-clang", "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER")
    "x86_64" -> Triple("x86_64-linux-android", "x86_64-linux-android${minimumSdk}-clang", "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER")
    "armeabi-v7a" -> Triple("armv7-linux-androideabi", "armv7a-linux-androideabi${minimumSdk}-clang", "CARGO_TARGET_ARMV7_LINUX_ANDROIDEABI_LINKER")
    else -> error("Unsupported ABI: $abi")
}

fun ndkHostTag(ndkDir: File): String {
    val prebuilt = ndkDir.resolve("toolchains/llvm/prebuilt")
    val candidates = listOf("darwin-x86_64", "darwin-arm64", "linux-x86_64")
    return candidates.firstOrNull { prebuilt.resolve(it).isDirectory }
        ?: error("No LLVM prebuilt toolchain found under $prebuilt")
}

val cargoBuild = tasks.register("cargoBuild") {
    outputs.upToDateWhen { false }
    doLast {
        val ndkDir = androidComponents.sdkComponents.ndkDirectory.get().asFile
        val hostBin = ndkDir.resolve("toolchains/llvm/prebuilt/${ndkHostTag(ndkDir)}/bin")
        val ar = hostBin.resolve("llvm-ar").absolutePath

        for (abi in abis) {
            val (rustTarget, clangName, linkerEnv) = abiToRustTarget(abi)
            val clang = hostBin.resolve(clangName).absolutePath
            val ccEnv = "CC_${rustTarget.replace('-', '_')}"
            val arEnv = "AR_${rustTarget.replace('-', '_')}"

            val proc = ProcessBuilder(
                "cargo", "build", "--release", "--lib", "--target", rustTarget
            )
                .directory(workspace)
                .inheritIO()
                .apply {
                    val env = environment()
                    env["ANDROID_NDK_HOME"] = ndkDir.absolutePath
                    env[linkerEnv] = clang
                    env[ccEnv] = clang
                    env[arEnv] = ar
                    env["CARGO_TARGET_${rustTarget.uppercase().replace('-', '_')}_RUSTFLAGS"] = "-C link-arg=-Wl,-z,max-page-size=16384"
                }
                .start()
            val code = proc.waitFor()
            check(code == 0) { "cargo build failed for $rustTarget (exit $code)" }

            val srcSo = workspace.resolve("target/$rustTarget/release/libresettick.so")
            val dstDir = rustLibraries.resolve(abi)
            dstDir.mkdirs()
            srcSo.copyTo(dstDir.resolve("libresettick.so"), overwrite = true)
        }
    }
}

tasks.named("preBuild") {
    dependsOn(cargoBuild)
}
