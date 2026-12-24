import org.jetbrains.kotlin.gradle.dsl.JvmTarget

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val releaseKeystore = System.getenv("SANDFIGHT_KEYSTORE")?.takeIf { it.isNotEmpty() }

fun signingVariable(name: String): String =
    System.getenv(name)?.takeIf { it.isNotEmpty() }
        ?: throw GradleException("La variable $name est requise avec SANDFIGHT_KEYSTORE")

android {
    namespace = "julesgrc0.sandfight.game"
    compileSdk = 36
    buildToolsVersion = "36.0.0"
    providers.gradleProperty("sandfightNdk").orNull?.let { ndkVersion = it }
    providers.gradleProperty("sandfightNdkPath").orNull?.let { ndkPath = it }

    defaultConfig {
        applicationId = "julesgrc0.sandfight.game"
        minSdk = 26
        targetSdk = 36
        versionCode = providers.gradleProperty("sandfightVersionCode").getOrElse("1").toInt()
        versionName = providers.gradleProperty("sandfightVersionName").getOrElse("0.0.0")
    }

    signingConfigs {
        create("shared") {
            storeFile = rootProject.file("public.keystore")
            storePassword = "sandfight"
            keyAlias = "sandfight"
            keyPassword = "sandfight"
        }
        if (releaseKeystore != null) {
            create("distribution") {
                storeFile = rootProject.file("../..").resolve(releaseKeystore)
                storePassword = signingVariable("SANDFIGHT_KEYSTORE_PASSWORD")
                keyAlias = signingVariable("SANDFIGHT_KEY_ALIAS")
                keyPassword = signingVariable("SANDFIGHT_KEY_PASSWORD")
            }
        }
    }

    buildTypes {
        debug {
            signingConfig = signingConfigs.getByName("shared")
        }
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName(
                if (releaseKeystore != null) "distribution" else "shared"
            )
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
}

kotlin {
    compilerOptions {
        jvmTarget.set(JvmTarget.JVM_17)
    }
}

dependencies {
    testImplementation("junit:junit:4.13.2")
}

abstract class IconResources : DefaultTask() {
    @get:InputFile
    abstract val source: RegularFileProperty

    @get:OutputDirectory
    abstract val output: DirectoryProperty

    @TaskAction
    fun copy() {
        val target = output.get().file("drawable-nodpi/icon_art.png").asFile
        source.get().asFile.copyTo(target, overwrite = true)
    }
}

androidComponents {
    onVariants { variant ->
        val icons = tasks.register<IconResources>("${variant.name}IconResources") {
            source.set(rootProject.layout.projectDirectory.file("../../web/static/icon-512.png"))
        }
        variant.sources.res?.addGeneratedSourceDirectory(icons, IconResources::output)
    }
}
