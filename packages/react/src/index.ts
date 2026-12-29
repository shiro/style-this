import type { ComponentType, CSSProperties, JSX } from "react";

type CssExtension = {
  readonly css: string;
};

/**
 * Styled components interpolate to their class name, e.g. `.${Button}:hover &`. Only in the types, to tell them from
 * other components (not a `unique symbol`, declaration files of users couldn't name it).
 */
type StyledReference = {
  readonly "~styled": true;
};

type TemplateExpression<StyleProps> =
  | string
  | number
  | StyledReference
  // render nothing, e.g. `${isLarge && "padding: 16px;"}`
  | false
  | null
  | undefined
  | ((styleProps: StyleProps) => string | number);

type PropsOf<BaseComponent> = BaseComponent extends ComponentType<infer P>
  ? P
  : JSX.IntrinsicElements[BaseComponent & keyof JSX.IntrinsicElements];

// keeps the members of union (e.g. discriminated) props apart
type DistributiveOmit<T, K extends PropertyKey> = T extends unknown
  ? Omit<T, K>
  : never;

// per union member, so members without style props don't drop the others'
// eslint-disable-next-line @typescript-eslint/no-empty-object-type -- adds nothing to an intersection, `unknown` would absorb the other union members
type BaseStylePropsOf<P> = P extends { styleProps: infer S } ? S : {};

// `any` passes the `props?: never` of the constraint, e.g. inferred from `(p: { props: any }) => ...`
type OwnStyleProps<StyleProps> = "props" extends keyof StyleProps
  ? Omit<StyleProps, "props">
  : StyleProps;

type StyledTemplateFn<
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- any component, `unknown` rejects components with props
  BaseComponent extends ComponentType<any> | keyof JSX.IntrinsicElements,
> = <
  // not `Record<string, never>`, its index signature allows reading any key
  // eslint-disable-next-line @typescript-eslint/no-explicit-any, @typescript-eslint/no-empty-object-type -- `unknown` rejects interfaces, `{}` is "no style props"
  StyleProps extends Record<string, any> & { props?: never } = {},
>(
  s: TemplateStringsArray,
  ...expr: Array<
    TemplateExpression<
      StyleProps &
        BaseStylePropsOf<PropsOf<BaseComponent>> & {
          // forwardRef passes `ref` separately, React never passes `key`
          props: DistributiveOmit<
            PropsOf<BaseComponent>,
            "styleProps" | "key" | "ref"
          >;
        }
    >
  >
) => StyledReference & ComponentType<
  PropsOf<BaseComponent> &
    (OwnStyleProps<StyleProps> extends Record<string, never>
      ? // eslint-disable-next-line @typescript-eslint/no-empty-object-type -- `Record<string, never>` would turn all props into `never`
        {}
      : { styleProps: OwnStyleProps<StyleProps> })
> &
  // eslint-disable-next-line @typescript-eslint/no-empty-object-type -- no static CSS, the component stays as is
  (OwnStyleProps<StyleProps> extends Record<string, never> ? CssExtension : {});

type StyledProxy =
  // for styled.div:
  { [Element in keyof JSX.IntrinsicElements]: StyledTemplateFn<Element> } &
    // for styled(BaseComponent) and styled('div'):
    (<P extends { className?: string; style?: CSSProperties; props?: never }>(
      baseComponent: ComponentType<P> | keyof JSX.IntrinsicElements,
    ) => StyledTemplateFn<ComponentType<P>>);

export const styled = new Proxy((() => {}) as unknown as StyledProxy, {
  // eslint-disable-next-line @typescript-eslint/no-explicit-any -- any component, `unknown` rejects components with props
  apply<BaseComponent extends ComponentType<any>>(
    _target: StyledProxy,
    _thisArg: unknown,
    [baseComponent]: [BaseComponent],
  ): StyledTemplateFn<BaseComponent> {
    return (..._args: unknown[]) => {
      throw new Error(
        `@style-this: called 'styled(${String(baseComponent)})' at runtime. This indicates an error in the transform.`,
      );
    };
  },
  get<Element extends keyof JSX.IntrinsicElements>(
    _target: StyledProxy,
    elementName: Element,
  ): StyledProxy[Element] {
    return (..._args: unknown[]) => {
      throw new Error(
        `@style-this: called 'styled.${String(elementName)}' at runtime. This indicates an error in the transform.`,
      );
    };
  },
});
