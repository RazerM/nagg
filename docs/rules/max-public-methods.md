# max-public-methods

## What it does

Checks for classes with too many public functions. Functions whose name starts
with an underscore are private.

## Why is this bad?

A class with a large interface is hard to learn and usually has several
responsibilities.

## Options

- [`max-public-methods`](../configuration.md#max-public-methods)
