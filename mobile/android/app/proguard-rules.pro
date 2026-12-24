# Servo's native engine calls back into its Java/Kotlin classes by
# name through JNI, and the AAR ships no consumer rules: keep them.
-keep class org.servo.** { *; }
# Our own shell is small; keep it intact for the same JNI/reflection
# safety. Dependencies are still shrunk and obfuscated.
-keep class org.mithu.** { *; }
