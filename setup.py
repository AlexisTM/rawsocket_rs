# setup.py
from setuptools import setup
from setuptools_rust import RustExtension

setup(
    name="rawsocket",
    version="0.1.0",
    classifiers=[
        "License :: OSI Approved :: MIT License",
        "Development Status :: 3 - Alpha",
        "Intended Audience :: Developers",
        "Programming Language :: Python",
        "Programming Language :: Rust",
        "Operating System :: POSIX :: Linux",
    ],
    packages=["rawsocket_rs"],
    rust_extensions=[
        RustExtension("rawsocket_rs.rawsocket_rs", "Cargo.toml", debug=False)
    ],
    include_package_data=True,
    zip_safe=False,
)
