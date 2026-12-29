import type { ComponentProps } from "react";
import { expectTypeOf, test } from "vitest";
import { styled } from "../src/index";

test("style functions get the style props, and the component's props in `props`", () => {
  const Button = styled.button<{ size: number }>`
    padding: ${(styleProps) => {
      expectTypeOf(styleProps.size).toEqualTypeOf<number>();
      expectTypeOf(styleProps.props.disabled).toEqualTypeOf<boolean | undefined>();
      // @ts-expect-error the component's props are only in `props`
      void styleProps.disabled;
      // @ts-expect-error React doesn't pass these in the props
      void styleProps.props.ref;
      // @ts-expect-error
      void styleProps.props.key;
      return styleProps.size;
    }}px;
  `;

  styled(Button)<{ color: string }>`
    color: ${(styleProps) => {
      // the base component's style props are part of the style props
      expectTypeOf(styleProps.size).toEqualTypeOf<number>();
      return styleProps.color;
    }};
  `;
});

test("without style props, reading an unknown key is an error", () => {
  const Button = styled.button`
    color: ${(styleProps) => {
      // @ts-expect-error
      void styleProps.colr;
      return styleProps.props.disabled ? "gray" : "black";
    }};
  `;

  expectTypeOf(Button.css).toEqualTypeOf<string>();
  expectTypeOf<{}>().toExtend<ComponentProps<typeof Button>>();
});

test("styled components can be used in selectors, other components can't", () => {
  const Static = styled.button`
    color: red;
  `;
  const Dynamic = styled(Static)<{ size: number }>`
    width: ${({ size }) => `${size}px`};
  `;

  styled.div<{ gap: number }>`
    ${Static.css}
    gap: ${({ gap }) => `${gap}px`};
    .${Static}:hover &,
    .${Dynamic} {
      color: blue;
    }
  `;

  const Plain = () => null;
  styled.div`
    ${
      // @ts-expect-error it isn't replaced with a class name
      Plain
    } {
      color: blue;
    }
  `;
});

test("`props` keeps the members of union props apart", () => {
  const Base = (
    _props: { className?: string } & (
      | { kind: "a"; a: string }
      | { kind: "b"; b: number }
    ),
  ) => null;

  styled(Base)`
    color: ${({ props }) => {
      expectTypeOf(props.kind).toEqualTypeOf<"a" | "b">();
      return props.kind === "a" ? props.a : props.b;
    }};
  `;
});

test("base style props of only some union members are kept", () => {
  const Base = (
    _props: { className?: string } & (
      | { kind: "a"; styleProps: { size: number } }
      | { kind: "b" }
    ),
  ) => null;

  styled(Base)<{ gap: number }>`
    padding: ${(styleProps) => {
      // @ts-expect-error not every member has style props
      void styleProps.size;
      return "size" in styleProps ? styleProps.size : styleProps.gap;
    }}px;
  `;
});

test("conditions can be interpolated", () => {
  const isLarge = false as boolean;
  const _Box = styled.div<{ color: string }>`
    ${isLarge && "padding: 16px;"}
    ${isLarge ? "margin: 16px;" : null}
    color: ${({ color }) => color};
  `;
  expectTypeOf<ComponentProps<typeof _Box>["styleProps"]>().toEqualTypeOf<{ color: string }>();

  // @ts-expect-error renders `true`
  styled.div`${true}`;
});

test("annotating `props` with `any` doesn't make it a style prop", () => {
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- the case tested
  type AnyProps = { props: any };

  const Static = styled.button`
    color: ${(p: AnyProps) => (p.props.disabled ? "gray" : "black")};
  `;
  expectTypeOf(Static.css).toEqualTypeOf<string>();
  expectTypeOf<ComponentProps<typeof Static>>().not.toHaveProperty("styleProps");

  const _Sized = styled.button`
    padding: ${(p: AnyProps & { size: number }) => p.size}px;
  `;
  expectTypeOf<ComponentProps<typeof _Sized>["styleProps"]>().toEqualTypeOf<{ size: number }>();
});
